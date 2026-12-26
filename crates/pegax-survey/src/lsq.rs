//! Ağırlıklı en küçük kareler (dolaylı ölçüler) ve uyuşumsuz ölçü sınırı.

use pegax_geom::math::{exp, ln, pow};
use std::f64::consts::PI;

/// Düzeltme denklemi: v = Σ aᵢ xᵢ − l; ağırlık 1/σ².
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub a: Vec<(usize, f64)>,
    pub l: f64,
    pub sigma: f64,
}

#[derive(Clone, Debug)]
pub struct Fit {
    pub x: Vec<f64>,
    /// ters ağırlık matrisi, satır satır
    pub q: Vec<f64>,
    pub v: Vec<f64>,
    /// ölçülerin serbestlik payı, 0–1
    pub r: Vec<f64>,
    pub dof: usize,
    /// birim ağırlıklı ölçünün standart sapması (sonsal); fazla ölçü yoksa 1
    pub s0: f64,
}
impl Fit {
    pub fn q(&self, i: usize, j: usize) -> f64 {
        self.q[i * self.x.len() + j]
    }
}

/// Bilinmeyen sayısının sınırı: matris yoğun tutulur.
pub const MAX: usize = 1500;

/// `None`: ağ belirsiz (tekil).
pub fn fit(n: usize, rows: &[Row]) -> Option<Fit> {
    let mut m = vec![0.0; n * n];
    let mut b = vec![0.0; n];
    for r in rows {
        let p = 1.0 / (r.sigma * r.sigma);
        for &(i, a) in &r.a {
            b[i] += p * a * r.l;
            for &(j, c) in &r.a {
                m[i * n + j] += p * a * c;
            }
        }
    }
    let q = invert(&m, n)?;
    let x: Vec<f64> = (0..n).map(|i| (0..n).map(|j| q[i * n + j] * b[j]).sum()).collect();
    let (mut v, mut r, mut sum) = (vec![], vec![], 0.0);
    for w in rows {
        let res = w.a.iter().map(|(i, a)| a * x[*i]).sum::<f64>() - w.l;
        let p = 1.0 / (w.sigma * w.sigma);
        let own: f64 =
            w.a.iter().flat_map(|(i, a)| w.a.iter().map(move |(j, c)| (i, a, j, c))).map(|(i, a, j, c)| a * c * q[i * n + j]).sum();
        sum += p * res * res;
        v.push(res);
        r.push((1.0 - p * own).clamp(0.0, 1.0));
    }
    let dof = rows.len().saturating_sub(n);
    let s0 = if dof > 0 { (sum / dof as f64).sqrt() } else { 1.0 };
    Some(Fit { x, q, v, r, dof, s0 })
}

/// Bakışımlı artı tanımlı matrisin tersi (Cholesky); köşegene göre ölçeklenir.
fn invert(m: &[f64], n: usize) -> Option<Vec<f64>> {
    let d: Vec<f64> = (0..n).map(|i| m[i * n + i].sqrt()).collect();
    if d.iter().any(|v| *v <= 0.0 || !v.is_finite()) {
        return None;
    }
    let mut l = vec![0.0; n * n];
    for i in 0..n {
        for j in 0..=i {
            let (a, b) = (&l[i * n..i * n + j], &l[j * n..j * n + j]);
            let s = m[i * n + j] / (d[i] * d[j]) - a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
            if i != j {
                l[i * n + j] = s / l[j * n + j];
            } else if s > 1e-10 {
                l[i * n + i] = s.sqrt();
            } else {
                return None;
            }
        }
    }
    // L⁻¹ sütun sütun, sonra L⁻ᵀ L⁻¹
    let mut k = vec![0.0; n * n];
    for c in 0..n {
        k[c * n + c] = 1.0 / l[c * n + c];
        for i in c + 1..n {
            let s: f64 = (c..i).map(|j| l[i * n + j] * k[j * n + c]).sum();
            k[i * n + c] = -s / l[i * n + i];
        }
    }
    let mut q = vec![0.0; n * n];
    for t in 0..n {
        for i in 0..=t {
            let f = k[t * n + i] / d[i];
            for j in 0..=t {
                q[i * n + j] += f * k[t * n + j] / d[j];
            }
        }
    }
    Some(q)
}

/// Gama fonksiyonunun logaritması (Lanczos), x > 0.
fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 6] =
        [76.18009172947146, -86.50532032941677, 24.01409824083091, -1.231739572450155, 0.1208650973866179e-2, -0.5395239384953e-5];
    let t = x + 5.5;
    let sum = C.iter().enumerate().fold(1.000000000190015, |s, (i, c)| s + c / (x + 1.0 + i as f64));
    (x + 0.5) * ln(t) - t + ln((2.0 * PI).sqrt() * sum / x)
}
/// Düzenlenmiş eksik beta (sürekli kesir).
fn beta(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - beta(b, a, 1.0 - x);
    }
    let front = exp(ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * ln(x) + b * ln(1.0 - x)) / a;
    let safe = |v: f64| if v.abs() < 1e-300 { 1e-300 } else { v };
    let (mut c, mut d) = (1.0, 1.0 / safe(1.0 - (a + b) * x / (a + 1.0)));
    let mut h = d;
    for m in 1..500 {
        let m = m as f64;
        let e = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        d = 1.0 / safe(1.0 + e * d);
        c = safe(1.0 + e / c);
        h *= d * c;
        let o = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / safe(1.0 + o * d);
        c = safe(1.0 + o / c);
        h *= d * c;
        if (d * c - 1.0).abs() < 1e-14 {
            break;
        }
    }
    front * h
}
/// Student dağılımının iki yanlı `alpha` sınırı.
pub fn student(dof: f64, alpha: f64) -> f64 {
    if dof == 1.0 {
        return 1.0 / pegax_geom::math::tan(PI * alpha / 2.0);
    }
    let tail = |t: f64| beta(dof / 2.0, 0.5, dof / (dof + t * t));
    let (mut lo, mut hi) = (0.0, 1.0);
    while tail(hi) > alpha && hi < 1e12 {
        hi *= 2.0;
    }
    for _ in 0..200 {
        let m = (lo + hi) / 2.0;
        *(if tail(m) > alpha { &mut lo } else { &mut hi }) = m;
    }
    (lo + hi) / 2.0
}
/// Pope'un τ sınırı: `count` ölçünün hepsi için güven 0,95 (BÖHHBÜY md. 27). Fazla ölçü 2'den azsa sınama yapılamaz.
pub fn tau(dof: usize, count: usize) -> Option<f64> {
    if dof < 2 || count == 0 {
        return None;
    }
    let f = dof as f64;
    let alpha = 1.0 - pow(0.95, 1.0 / count as f64);
    let t = student(f - 1.0, alpha);
    Some(f.sqrt() * t / (f - 1.0 + t * t).sqrt())
}
/// Hata elipsi: yarı eksenler ve büyük eksenin semti; `q`: [xx, xy, yy] (x doğu, y kuzey) kovaryans.
pub fn ellipse([xx, xy, yy]: [f64; 3]) -> [f64; 3] {
    let w = ((xx - yy) * (xx - yy) + 4.0 * xy * xy).sqrt();
    let axis = |s: f64| ((xx + yy + s) / 2.0).max(0.0).sqrt();
    let turn = if w > 0.0 {
        // kuzeyden: tan 2θ = 2·xy / (yy − xx)
        let half = pegax_geom::math::atan2(2.0 * xy, yy - xx) / 2.0;
        half.rem_euclid(PI)
    } else {
        0.0
    };
    [axis(w), axis(-w), turn]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Yayımlanmış Student ve τ çizelgeleri.
    #[test]
    fn limits_match_the_tables() {
        for (f, a, t) in [
            (1.0, 0.05, 12.7062),
            (2.0, 0.05, 4.3027),
            (5.0, 0.01, 4.0321),
            (10.0, 0.05, 2.2281),
            (30.0, 0.05, 2.0423),
            (120.0, 0.01, 2.6174),
        ] {
            assert!((student(f, a) - t).abs() < 1e-4, "{f} {a}: {}", student(f, a));
        }
        // tek ölçü, α = 0,05: çizelgeden t(9) = 2,2622; τ = √10·t/√(9 + t²)
        assert!((tau(10, 1).unwrap() - 1.9039).abs() < 1e-4, "{:?}", tau(10, 1));
        assert_eq!(tau(1, 5), None);
    }
}
