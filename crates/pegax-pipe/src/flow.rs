//! Boru kesitinde akış, debiler ve yağış.

use pegax_geom::math::{acos, exp, ln, pow, sin};
use std::f64::consts::PI;

pub const G: f64 = 9.81;

/// Su kesitinin merkez açısı, rad (Ek-1, 1.18.e); `fill` = h/D.
fn angle(fill: f64) -> f64 {
    2.0 * acos((1.0 - 2.0 * fill).clamp(-1.0, 1.0))
}
/// Dolu akışa oranla (debi, hız) (Ek-1, 1.18.a–b).
pub fn ratios(fill: f64) -> [f64; 2] {
    if fill <= 0.0 {
        return [0.0; 2];
    }
    let t = angle(fill);
    let v = pow((t - sin(t)) / t, 2.0 / 3.0);
    [(t - sin(t)) / (2.0 * PI) * v, v]
}
/// Dolu akışta hız (Manning).
pub fn full_velocity(d: f64, slope: f64, n: f64) -> f64 {
    pow(d / 4.0, 2.0 / 3.0) * slope.max(0.0).sqrt() / n
}
pub fn full_flow(d: f64, slope: f64, n: f64) -> f64 {
    full_velocity(d, slope, n) * PI * d * d / 4.0
}
/// Debinin en büyük olduğu doluluk; üstünde aynı debi iki derinlikte akar, küçüğü geçerlidir.
pub const PEAK: f64 = 0.938_181_0;

/// `q` debisinin doluluğu (h/D); boruya sığmıyorsa yok.
pub fn fill(q: f64, d: f64, slope: f64, n: f64) -> Option<f64> {
    let k = q / full_flow(d, slope, n);
    if q <= 0.0 {
        return Some(0.0);
    }
    if k.is_nan() || k > ratios(PEAK)[0] {
        return None;
    }
    let (mut a, mut b) = (0.0, PEAK);
    for _ in 0..60 {
        let m = (a + b) / 2.0;
        if ratios(m)[0] < k {
            a = m;
        } else {
            b = m;
        }
    }
    Some((a + b) / 2.0)
}

/// Pik atıksu debisi, m³/s (Ek-1, 1.3.2.2): evsel ortalama debi Babbitt katsayısıyla, endüstriyel debi 2 ile çarpılır, sızma eklenir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sewage {
    pub population: f64,
    /// L/kişi·gün
    pub use_per_head: f64,
    /// ortalama endüstriyel debi, L/s
    pub industry: f64,
    /// toplama alanı, ha
    pub area: f64,
}
impl Sewage {
    /// Babbitt katsayısı (Ek-1, 1.9); 1000 kişinin altında 5'te kalır.
    pub fn babbitt(population: f64) -> f64 {
        19.905 / pow(population.max(1000.0), 0.2)
    }
    pub fn domestic(&self) -> f64 {
        self.population * self.use_per_head / 86_400.0 / 1000.0
    }
    /// [evsel pik, endüstriyel pik, sızma]
    pub fn peak(&self) -> [f64; 3] {
        [Sewage::babbitt(self.population) * self.domestic(), 2.0 * self.industry / 1000.0, 0.1 * self.area / 1000.0]
    }
}

/// Yağış şiddeti–süre eğrisi: (dakika, mm/saat), süreye göre artan sırada.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rain(Vec<[f64; 2]>);
impl Rain {
    /// `None`: süreler artmıyor, şiddet artı değil ya da nokta yok.
    pub fn new(mut p: Vec<[f64; 2]>) -> Option<Rain> {
        p.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let good = p.iter().flatten().all(|v| *v > 0.0 && v.is_finite()) && p.windows(2).all(|w| w[0][0] < w[1][0] && w[0][1] >= w[1][1]);
        (good && !p.is_empty()).then_some(Rain(p))
    }
    /// `t` dakikalık yağışın şiddeti, mm/saat. Noktalar arasında log–log doğrusal; ilk süreden kısada ilk değer, son süreden
    /// uzunda son parçanın uzantısı.
    pub fn intensity(&self, t: f64) -> f64 {
        let p = &self.0;
        if t <= p[0][0] || p.len() == 1 {
            return p[0][1];
        }
        let i = p.iter().position(|v| v[0] >= t).unwrap_or(p.len() - 1);
        let (a, b) = (p[i - 1], p[i]);
        let k = ln(t / a[0]) / ln(b[0] / a[0]);
        exp(ln(a[1]) + (ln(b[1]) - ln(a[1])) * k)
    }
    pub fn first(&self) -> f64 {
        self.0[0][0]
    }
}
/// Rasyonel yöntem, m³/s: `ca` = Σ C·A (ha), `i` mm/saat.
pub fn rational(ca: f64, i: f64) -> f64 {
    ca * i / 360.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} {b}");
    }

    /// Kesiti yatay şeritlere bölen bağımsız integral.
    fn strips(fill: f64) -> [f64; 2] {
        let n = 200_000;
        let (mut area, mut wet) = (0.0, 0.0);
        for i in 0..n {
            let [a, b] = [i, i + 1].map(|k| fill * k as f64 / n as f64 - 0.5);
            let half = |y: f64| (0.25 - y * y).max(0.0).sqrt();
            area += (half(a) + half(b)) * (b - a);
            wet += 2.0 * ((half(b) - half(a)).powi(2) + (b - a).powi(2)).sqrt();
        }
        let r = area / wet;
        let v = (r / 0.25).powf(2.0 / 3.0);
        [area / (PI / 4.0) * v, v]
    }

    #[test]
    fn partly_full_section() {
        for f in [0.05, 0.2, 0.5, 0.75, 0.9381, 0.99] {
            let ([q, v], [a, b]) = (ratios(f), strips(f));
            near(q, a, 1e-4);
            near(v, b, 1e-4);
        }
        near(ratios(0.5)[0], 0.5, 1e-15);
        near(ratios(0.5)[1], 1.0, 1e-15);
        // en büyük debi %93,8, en büyük hız %81,3 dolulukta
        assert!(ratios(PEAK)[0] > ratios(PEAK - 1e-3)[0] && ratios(PEAK)[0] > ratios(PEAK + 1e-3)[0]);
        near(ratios(PEAK)[0], 1.0757, 1e-4);
        assert!(ratios(0.8128)[1] > ratios(0.80)[1] && ratios(0.8128)[1] > ratios(0.82)[1]);
    }

    #[test]
    fn depth_of_a_flow() {
        // Ø300, ‰5, n = 0,013: 68,4 L/s, 0,967 m/s
        near(full_flow(0.3, 0.005, 0.013), 0.06838, 1e-5);
        near(full_velocity(0.3, 0.005, 0.013), 0.9673, 1e-4);
        for f in [0.01, 0.3, 0.5, 0.8, 0.93] {
            let q = ratios(f)[0] * full_flow(0.4, 0.01, 0.013);
            near(fill(q, 0.4, 0.01, 0.013).unwrap(), f, 1e-9);
        }
        assert_eq!(fill(0.08, 0.3, 0.005, 0.013), None);
        assert_eq!(fill(0.01, 0.3, 0.0, 0.013), None);
        assert_eq!(fill(0.0, 0.3, 0.005, 0.013), Some(0.0));
    }

    #[test]
    fn sewage() {
        // 19,905 = 5·1000^0,2: Babbitt'in 5/p^0,2 (p bin kişi) bağıntısı
        near(Sewage::babbitt(1000.0), 5.0, 1e-3);
        near(Sewage::babbitt(200.0), 5.0, 1e-3);
        near(Sewage::babbitt(32_000.0), 2.5, 1e-3);
        let s = Sewage { population: 32_000.0, use_per_head: 108.0, industry: 3.0, area: 50.0 };
        near(s.domestic(), 0.040, 1e-12);
        let p = s.peak();
        near(p[0], 0.1, 1e-4);
        near(p[1], 0.006, 1e-15);
        near(p[2], 0.005, 1e-15);
    }

    #[test]
    fn rain() {
        // i = 600·t^-0,6 eğrisi log–log'da doğrudur: ara ve uzatılan değerler kesin
        let i = |t: f64| 600.0 * t.powf(-0.6);
        let r = Rain::new([30.0, 5.0, 15.0, 10.0].map(|t| [t, i(t)]).to_vec()).unwrap();
        for t in [5.0, 7.0, 12.0, 30.0, 55.0] {
            near(r.intensity(t), i(t), 1e-10);
        }
        near(r.intensity(2.0), i(5.0), 1e-12);
        assert_eq!(Rain::new(vec![[5.0, 80.0], [5.0, 70.0]]), None);
        assert_eq!(Rain::new(vec![[5.0, 80.0], [10.0, 90.0]]), None);
        assert_eq!(Rain::new(vec![]), None);
        // 1 ha'ya 1 saatte 36 mm: 360 m³ → 0,1 m³/s
        near(rational(1.0, 36.0), 0.1, 1e-15);
    }
}
