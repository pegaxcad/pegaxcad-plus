//! Tapu Planlarında Yanılma Sınırının Belirlenmesi Hakkında Yönetmelik (27.9.2022, 31966).

use crate::polygon::area;
use crate::P2;
use pegax_geom::math::hypot;

/// Arşiv onaylı koordinatla hesaplanan alanın yanılma sınırı, m² (md. 8/2): artan oranlı.
pub fn archive(f: f64) -> f64 {
    const STEPS: [(f64, f64); 7] =
        [(10.0, 0.05), (100.0, 0.02), (500.0, 0.01), (1000.0, 0.005), (5000.0, 0.004), (25_000.0, 0.003), (f64::INFINITY, 0.0015)];
    let (mut low, mut sum) = (0.0, 0.0);
    for (high, rate) in STEPS {
        sum += (f.min(high) - low).max(0.0) * rate;
        low = high;
    }
    sum
}

/// Geçici koordinatlı parselin iç ve dış yanılma sınırı (md. 8/5): her köşe `u` yarıçaplı hata çemberindeyken kurulabilen en
/// küçük ve en büyük alan. Yönetmelik çemberi 1 gradla böler; burada her köşenin en uygun yönü kapalı formülle bulunur, köşeler
/// birbirini etkilediği için değişmeyene dek yinelenir.
pub fn provisional(ring: &[P2], u: f64) -> [f64; 2] {
    let n = ring.len();
    let turn = area(ring).signum();
    [-1.0, 1.0].map(|side| {
        let mut v = ring.to_vec();
        let mut last = area(&v) * turn;
        for _ in 0..200 {
            for i in 0..n {
                // alanın köşeye göre türevi, komşular arasındaki kirişe diktir
                let (a, b) = (v[(i + n - 1) % n], v[(i + 1) % n]);
                let d = [(b[1] - a[1]) * turn * side, (a[0] - b[0]) * turn * side];
                let l = hypot(d[0], d[1]);
                if l > 0.0 {
                    v[i] = [ring[i][0] + d[0] / l * u, ring[i][1] + d[1] / l * u];
                }
            }
            let now = area(&v) * turn;
            if (now - last).abs() < 1e-9 * now.abs() {
                break;
            }
            last = now;
        }
        last
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn archive_steps_of_the_regulation() {
        // yönetmelikteki "En Çok Değer" sütunu
        for (f, want) in [(10.0, 0.5), (100.0, 2.3), (500.0, 6.3), (1000.0, 8.8), (5000.0, 24.8), (25_000.0, 84.8), (35_000.0, 99.8)] {
            assert!((archive(f) - want).abs() < 1e-9, "{f}");
        }
        assert!((archive(750.0) - 7.55).abs() < 1e-9);
    }

    #[test]
    fn error_circles_of_a_square() {
        // karede en büyük alan, köşelerin köşegen boyunca açılmasıdır: kenar a + u·√2
        let (a, u) = (30.0, 0.21);
        let sq = [[0.0, 0.0], [a, 0.0], [a, a], [0.0, a]];
        let r = provisional(&sq, u);
        for (got, side) in [(r[0], a - u * 2f64.sqrt()), (r[1], a + u * 2f64.sqrt())] {
            assert!((got - side * side).abs() < 1e-6);
        }
        let mut back = sq;
        back.reverse();
        assert!((provisional(&back, u)[1] - r[1]).abs() < 1e-9);
        // hiçbir ızgara denemesi sınırı aşmaz
        for k in 0..400 {
            let t = k as f64 * std::f64::consts::PI / 200.0;
            let v: Vec<P2> =
                sq.iter().enumerate().map(|(i, p)| [p[0] + u * (t + i as f64).cos(), p[1] + u * (t * i as f64).sin()]).collect();
            assert!(area(&v) <= r[1] && area(&v) >= r[0]);
        }
    }
}
