//! Elipsoit üzerindeki alan ve noktanın ölçek katsayısı.

use crate::library::to_xyz;
use crate::Crs;
use pegax_geom::math::{ln, sin, to_radians};

/// Kenar bundan uzun parçalara bölünmez, m.
const STEP: f64 = 100.0;

/// `∫ M·N·cos φ dφ`: ekvatordan enleme kadar bir radyanlık boylam diliminin alanı.
fn strip(lat: f64, (a, rf): (f64, f64)) -> f64 {
    let e2 = (2.0 - 1.0 / rf) / rf;
    let (e, s) = (e2.sqrt(), sin(to_radians(lat)));
    let log = if e > 0.0 { ln((1.0 + e * s) / (1.0 - e * s)) / (2.0 * e) } else { s };
    a * a * (1.0 - e2) / 2.0 * (s / (1.0 - e2 * s * s) + log)
}

impl Crs {
    /// Kenarları çizimde düz olan halkanın, sistemin elipsoidindeki işaretli alanı (sola dönüşte artı), m². Sistemin
    /// tersi yoksa `None`.
    pub fn ellipsoid_area(&self, ring: &[[f64; 2]]) -> Option<f64> {
        let ell = self.ellipsoid();
        let first = *ring.first()?;
        // büyük sayının farkında basamak yitmesin: her şey ilk noktaya göre
        let o = self.own_place(first[0], first[1]);
        let base = strip(o[0], ell);
        let at = |p: [f64; 2]| {
            let g = self.own_place(p[0], p[1]);
            (to_radians(g[1] - o[1]), strip(g[0], ell) - base)
        };
        let mut sum = 0.0;
        for (k, a) in ring.iter().enumerate() {
            let b = ring[(k + 1) % ring.len()];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let n = (pegax_geom::math::hypot(dx, dy) / STEP).ceil().clamp(1.0, 100_000.0);
            let mut p = at(*a);
            for i in 0..n as usize {
                let q = |t: f64| at([a[0] + dx * (i as f64 + t) / n, a[1] + dy * (i as f64 + t) / n]);
                let (m, e) = (q(0.5), q(1.0));
                // ∫F dλ: ikisi de parçada ikinci derece alınır
                sum += (e.0 - p.0) * (p.1 + 4.0 * m.1 + e.1) / 6.0 + (p.0 + e.0 - 2.0 * m.0) * (e.1 - p.1) / 3.0;
                p = e;
            }
        }
        // boylam doğuya, enlem kuzeye: ∮F dλ saat yönünde artıdır. Eksenleri ters sistemde (TMSO) yön korunur
        sum.is_finite().then_some(-sum)
    }

    /// Noktadaki uzunluk ölçeği (projeksiyon / elipsoit), doğu ve kuzey doğrultularının ortalaması. Açı koruyan
    /// projeksiyonda her yönde aynıdır.
    pub fn point_scale(&self, p: [f64; 2]) -> Option<f64> {
        // merkezi fark, m: kesme hatası h²/R² < 1e-12
        const D: f64 = 5.0;
        let ell = self.ellipsoid();
        let xyz = |x: f64, y: f64| {
            let g = self.own_place(x, y);
            to_xyz(g[0], g[1], ell)
        };
        let side = |dx: f64, dy: f64| {
            let (a, b) = (xyz(p[0] - dx, p[1] - dy), xyz(p[0] + dx, p[1] + dy));
            ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() / (2.0 * D)
        };
        let k = 2.0 / (side(D, 0.0) + side(0.0, D));
        (k.is_finite() && (0.5..2.0).contains(&k)).then_some(k)
    }
}
