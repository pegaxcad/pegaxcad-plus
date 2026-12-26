//! Kesin prizma hacmi: kapalı formüller, ızgara yöntemi ve en kesit yöntemiyle karşılaştırma.
use pegax_tin::analysis::{self, MAX_CELLS};
use pegax_tin::prism::{between, by_sections, inside, section, volume, Design};
use pegax_tin::{Builder, Tin};

const O: [f64; 2] = [465_000.0, 4_204_000.0];

/// `n × n` hücreli, `side` m kenarlı yüzey; köşegenler `flip` ile döner.
fn surface(n: usize, side: f64, flip: bool, z: impl Fn(f64, f64) -> f64) -> Tin {
    let mut b = Builder::default();
    let c = side / n as f64;
    let p = |i: usize, j: usize| {
        let (x, y) = (i as f64 * c, j as f64 * c);
        [O[0] + x, O[1] + y, z(x, y)]
    };
    for i in 0..n {
        for j in 0..n {
            let q = [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)];
            let t = if flip { [[0, 1, 3], [1, 2, 3]] } else { [[0, 1, 2], [0, 2, 3]] };
            t.iter().for_each(|t| b.add(t.map(|k| q[k]), 0).unwrap());
        }
    }
    Tin::new(b.build().unwrap())
}
fn at(p: &[[f64; 2]]) -> Vec<[f64; 2]> {
    p.iter().map(|q| [O[0] + q[0], O[1] + q[1]]).collect()
}
#[track_caller]
fn near(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} ≠ {b}");
}

/// Eğik düzlem ile yatay platform: z = 100 + x/10, kot 101 → sıfır çizgisi x = 10; 40 × 40.
#[test]
fn plane_against_a_level() {
    let t = surface(7, 40.0, false, |x, _| 100.0 + x / 10.0);
    let v = volume(&t, Design::Level(101.0), None);
    near(v.fill, 10.0 * 1.0 / 2.0 * 40.0, 1e-6);
    near(v.cut, 30.0 * 3.0 / 2.0 * 40.0, 1e-6);
    near(v.fill_area, 400.0, 1e-6);
    near(v.cut_area, 1200.0, 1e-6);
    assert_eq!(v.zero.len(), 1);
    assert!(v.zero[0].iter().all(|p| (p[0] - O[0] - 10.0).abs() < 1e-6));
    near(analysis::path_length(&v.zero[0]), 40.0, 1e-6);
}

/// Sıfır çizgisi üçgen kenarlarının üstünde: 8 × 8 hücrede x = 10 bir kenar dizisidir.
#[test]
fn zero_line_on_the_edges() {
    for flip in [false, true] {
        let v = volume(&surface(8, 40.0, flip, |x, _| 100.0 + x / 10.0), Design::Level(101.0), None);
        near(v.cut_area, 1200.0, 1e-6);
        assert_eq!(v.zero.len(), 1);
        assert!(v.zero[0].iter().all(|p| (p[0] - O[0] - 10.0).abs() < 1e-6));
        near(analysis::path_length(&v.zero[0]), 40.0, 1e-6);
    }
}

/// İçbükey sınır (L): alan ve momentten bulunan hacim.
#[test]
fn concave_boundary() {
    let t = surface(9, 40.0, true, |x, y| 50.0 + 0.1 * x - 0.05 * y);
    let ring = at(&[[5.0, 5.0], [35.0, 5.0], [35.0, 15.0], [15.0, 15.0], [15.0, 35.0], [5.0, 35.0]]);
    let v = volume(&t, Design::Level(40.0), Some(&ring));
    // 30×10 ve 10×20 dikdörtgenler, ortaları (20, 10) ve (10, 25)
    let exact = 300.0 * (10.0 + 2.0 - 0.5) + 200.0 * (10.0 + 1.0 - 1.25);
    near(v.cut, exact, 1e-6);
    near(v.area, 500.0, 1e-6);
    assert_eq!((v.fill, v.zero.len()), (0.0, 0));
    // saat yönünde verilen sınır aynı sonucu verir
    let back: Vec<_> = ring.iter().rev().copied().collect();
    near(volume(&t, Design::Level(40.0), Some(&back)).cut, exact, 1e-6);
}

/// Üçgenleri çakışmayan iki eğri yüzey: net hacim ayrı ayrı bulunan farktır, kazı ve dolgu ızgara yöntemine yakınsar.
#[test]
fn surface_against_a_surface() {
    let wave = |x: f64, y: f64| 100.0 + (x / 9.0).sin() + (y / 7.0).cos();
    let (g, d) = (surface(23, 60.0, false, wave), surface(17, 60.0, true, |x, y| 100.0 + 0.02 * x - 0.01 * y + (x / 13.0).cos()));
    let ring = at(&[[3.0, 4.0], [55.0, 9.0], [48.0, 52.0], [30.0, 20.0], [8.0, 50.0]]);
    let v = volume(&g, Design::Surface(&d), Some(&ring));
    let (a, b) = (volume(&g, Design::Level(0.0), Some(&ring)), volume(&d, Design::Level(0.0), Some(&ring)));
    near(v.cut - v.fill, a.cut - b.cut, 1e-6);
    near(v.area, pegax_area(&ring), 1e-6);
    let r = analysis::volume(&g, |x, y| d.z_at(x, y), Some(&ring), MAX_CELLS);
    near(v.cut, r.cut, r.cut * 2e-3);
    near(v.fill, r.fill, r.fill * 2e-3);
    // sık kesitlerin ortalama alanı, kesitin yönünden bağımsız
    for angle in [0.0, 0.7] {
        let ([cut, fill], n) = by_sections(&g, Design::Surface(&d), Some(&ring), angle, 0.25);
        near(cut, v.cut, v.cut * 2e-3);
        near(fill, v.fill, v.fill * 2e-3);
        assert!(n > 100);
    }
}
fn pegax_area(r: &[[f64; 2]]) -> f64 {
    let o = r[0];
    let c = |a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (b[0] - o[0]) * (a[1] - o[1]);
    (0..r.len()).map(|i| c(r[i], r[(i + 1) % r.len()])).sum::<f64>().abs() / 2.0
}

/// Dikdörtgende kesit sayısı ve ortalama alan formülü: alan doğrusal değiştiği için kesindir; aralık tam bölünmez.
#[test]
fn sections_are_exact_for_a_plane() {
    let t = surface(5, 50.0, false, |_, y| 10.0 + 0.1 * y);
    let ring = at(&[[5.0, 5.0], [25.0, 5.0], [25.0, 38.0], [5.0, 38.0]]);
    let ([cut, fill], n) = by_sections(&t, Design::Level(10.0), Some(&ring), 0.0, 10.0);
    near(cut, 20.0 * 33.0 * 2.15, 1e-3);
    assert_eq!((fill, n), (0.0, 5));
    let c = section(&t, Design::Level(12.0), Some(&ring), [O[0], O[1] + 30.0], [O[0] + 50.0, O[1] + 30.0]);
    near(c.area[0], 20.0, 1e-6);
    near(c.ground[0][0], 5.0, 1e-6);
}

#[test]
fn areas_between_lines() {
    assert_eq!(between(&[[0.0, 1.0], [2.0, -1.0]], &[[0.0, 0.0], [2.0, 0.0]]), [0.5, 0.5]);
    // düşey basamak ve boşluk
    let d = [[0.0, 0.0], [1.0, 0.0], [1.0, 2.0], [2.0, 2.0]];
    assert_eq!(between(&[[0.0, 1.0], [2.0, 1.0]], &d), [1.0, 1.0]);
    assert_eq!(between(&[[0.0, 1.0], [1.0, 1.0], [1.5, f64::NAN], [2.0, 1.0], [3.0, 1.0]], &[[0.0, 0.0], [3.0, 0.0]]), [2.0, 0.0]);
    let u = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [7.0, 10.0], [7.0, 3.0], [3.0, 3.0], [3.0, 10.0], [0.0, 10.0]];
    assert_eq!(inside(&u, [-5.0, 5.0], [15.0, 5.0]), [[5.0, 8.0], [12.0, 15.0]]);
}
