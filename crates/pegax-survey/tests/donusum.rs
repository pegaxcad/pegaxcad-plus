//! Bölüm 15: ortak noktalarla dönüşüm. Parametreler bilinen, veriler ondan üretilmiştir.

use pegax_survey::transform::{fit, Common};

fn pairs(n: usize, f: impl Fn(f64, f64) -> [f64; 2]) -> Vec<Common> {
    // düzgün dağılmış, simetrik olmayan noktalar
    let at = |k: usize| [500.0 + 137.0 * ((k * 7) % 11) as f64, 800.0 + 91.0 * ((k * 5) % 13) as f64];
    (0..n).map(|k| (k, at(k))).map(|(k, p)| Common { name: format!("N{k}"), from: p, to: f(p[0], p[1]) }).collect()
}

/// T15.04: Helmert ve afin parametreleri 1e-9 bağıl hatayla geri bulunur.
#[test]
fn parameters_are_recovered() {
    let (a, b) = (1.000_123 * 0.3f64.cos(), 1.000_123 * 0.3f64.sin());
    let f = fit(&pairs(8, |x, y| [465_000.0 + a * x + b * y, 4_204_000.0 - b * x + a * y]), false).unwrap();
    for (got, want) in f.m.iter().zip([a, b, 465_000.0, -b, a, 4_204_000.0]) {
        assert!((got - want).abs() < 1e-9 * want.abs().max(1.0), "{got} {want}");
    }
    let m = [1.002, 0.031, 465_100.0, -0.027, 0.998, 4_204_050.0];
    let f = fit(&pairs(8, |x, y| [m[0] * x + m[1] * y + m[2], m[3] * x + m[4] * y + m[5]]), true).unwrap();
    for (got, want) in f.m.iter().zip(m) {
        assert!((got - want).abs() < 1e-9 * want.abs().max(1.0), "{got} {want}");
    }
    assert!(f.suspect.is_none());
}

/// T15.05: yarım metre hatalı tek nokta dışlanmak üzere önerilir; dağınık küçük hatalarda öneri yoktur.
#[test]
fn a_wrong_point_is_suggested() {
    let noise = |k: usize, s: f64| s * (((k * 37 + 11) % 17) as f64 / 8.0 - 1.0);
    for affine in [false, true] {
        for bad in 0..8 {
            let mut p = pairs(8, |x, y| [1000.0 + x, 2000.0 + y]);
            for (k, c) in p.iter_mut().enumerate() {
                c.to = [c.to[0] + noise(k, 0.01), c.to[1] + noise(k + 5, 0.01)];
            }
            assert_eq!(fit(&p, affine).unwrap().suspect, None, "{affine}");
            p[bad].to[1] += 0.5;
            assert_eq!(fit(&p, affine).unwrap().suspect, Some(bad), "{affine} {bad}");
        }
    }
}
