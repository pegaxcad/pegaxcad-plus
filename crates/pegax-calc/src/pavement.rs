//! Üstyapı metrajı: tabakaların alanı, hacmi ve ağırlığı. Tabakanın kesiti, üstü dar altı geniş bir yamuktur; hacim, genişliğin ve
//! eğriliğin istasyonla doğrusal değiştiği aralıklarda kesin integraldir (kurpta dış kenar daha uzundur).

use crate::road::Design;
use serde::Serialize;

/// Bir tabakanın metrajı.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Amount {
    /// üst yüzeyinin alanı, m²
    pub area: f64,
    pub volume: f64,
    /// t; birim ağırlığı verilmemişse yok
    pub mass: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Pavement {
    /// `Road::layers` sırasıyla
    pub layers: Vec<Amount>,
    /// tabakaların derinliğinde, platformun içinde kalan ve tabakaların doldurmadığı hacim (banket ve kenar dolgusu)
    pub rest: f64,
}

/// Üçüncü dereceye kadar kesin.
fn simpson<const N: usize>(a: f64, b: f64, f: impl Fn(f64) -> [f64; N]) -> [f64; N] {
    let (p, q, r) = (f(a), f((a + b) / 2.0), f(b));
    std::array::from_fn(|i| (p[i] + 4.0 * q[i] + r[i]) * (b - a) / 6.0)
}

pub fn pavement(d: &Design) -> Pavement {
    let u = &d.used;
    let l = d.alignment.length;
    let mut stops = d.alignment.main_points();
    stops.extend(d.width_breaks());
    stops.extend([0.0, l]);
    stops.sort_by(f64::total_cmp);
    stops.dedup();
    let mut out = Pavement::default();
    let mut top = 0.0;
    for layer in &d.layers {
        let t = layer.depth();
        let extra = if layer.extra.is_finite() { layer.extra } else { 0.0 };
        let mut sum = [0.0; 3];
        for w in stops.windows(2).filter(|w| w[1] > w[0]) {
            let ds = w[1] - w[0];
            // eğrilik ana noktada sıçrayabilir: aralığın içinden okunur
            let k = [1e-6, 1.0 - 1e-6].map(|f| d.alignment.at(w[0] + ds * f).k);
            let part = simpson(w[0], w[1], |s| {
                let k = k[0] + (k[1] - k[0]) * (s - w[0]) / ds;
                let mut at = [0.0; 3];
                for (q, sign) in d.sides(s).iter().zip([-1.0, 1.0]) {
                    let edge = d.half_width(q);
                    let first = edge - if layer.shoulder { 0.0 } else { q.shoulder } + extra;
                    // refüjden `x`'e kadar yüzey: ∫(1 + k·x)dx
                    let strip = |x: f64| {
                        let x = x.max(q.median);
                        x - q.median + sign * k * (x * x - q.median * q.median) / 2.0
                    };
                    let outer = |z: f64| first + u.layer_slope * z;
                    // tabakanın kenarı platformun dışına çıkarsa boşluk orada biter
                    let cross = if u.layer_slope > 0.0 { ((edge - first) / u.layer_slope).clamp(top, top + t) } else { top };
                    let mut volume = [0.0; 2];
                    for (a, b) in [(top, cross), (cross, top + t)] {
                        let v = simpson(a, b, |z| [strip(outer(z)), (strip(edge) - strip(outer(z).min(edge)))]);
                        volume = [volume[0] + v[0], volume[1] + v[1]];
                    }
                    at[0] += strip(outer(top));
                    at[1] += volume[0];
                    at[2] += volume[1];
                }
                at
            });
            sum = std::array::from_fn(|i| sum[i] + part[i]);
        }
        let mass = layer.density.filter(|v| v.is_finite() && *v > 0.0).map(|v| v * sum[1]);
        out.layers.push(Amount { area: sum[0], volume: sum[1], mass });
        out.rest += sum[2];
        top += t;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::Pi;
    use crate::profile::Pvi;
    use crate::road::{LaneChange, Layer, Road};
    use std::f64::consts::PI;

    fn layer(thickness: f64, shoulder: bool, extra: f64) -> Layer {
        Layer { thickness, shoulder, extra, density: Some(2.4), ..Default::default() }
    }
    fn road(pis: &[(f64, f64, Option<f64>)]) -> Road {
        Road {
            pis: pis.iter().map(|p| Pi { x: p.0, y: p.1, r: p.2, ls: Some(0.0), ..Default::default() }).collect(),
            pvis: [0.0, 100.0].map(|s| Pvi { s, z: 0.0, l: None, ..Default::default() }).to_vec(),
            lanes: Some(3.5),
            shoulder: Some(1.5),
            widening: false,
            layers: vec![layer(0.05, false, 0.0), layer(0.2, true, 0.1)],
            layer_slope: Some(1.0),
            ..Default::default()
        }
    }
    fn of(r: &Road) -> (Design, Pavement) {
        let d = Design::new(r, |_| vec![]).unwrap();
        let p = pavement(&d);
        (d, p)
    }
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9 * b.abs().max(1.0), "{a} {b}");
    }

    /// 100 m düz yol. Aşınma: üstte 7,0, altta 7,1 m; temel: platform 10 + 2·0,1 ve üstünden 5 cm şev → üstte 10,3, altta 10,7 m.
    #[test]
    fn straight_road_by_hand() {
        let (d, p) = of(&road(&[(0.0, 0.0, None), (100.0, 0.0, None)]));
        near(d.used.pavement, 0.25);
        near(p.layers[0].area, 700.0);
        near(p.layers[0].volume, 0.05 * 7.05 * 100.0);
        near(p.layers[0].mass.unwrap(), 2.4 * 0.05 * 7.05 * 100.0);
        near(p.layers[1].area, 1030.0);
        near(p.layers[1].volume, 0.2 * 10.5 * 100.0);
        // yalnız aşınmanın yanı: 10 − 7,05 m
        near(p.rest, 0.05 * 2.95 * 100.0);
        // şevli kenar platform kenarını tabakanın ortasında geçer
        let mut r = road(&[(0.0, 0.0, None), (100.0, 0.0, None)]);
        (r.layers, r.layer_slope) = (vec![layer(0.4, true, -0.1)], Some(0.5));
        // boşluk: 0,1 taban ve 0,2 yükseklikte iki üçgen
        near(of(&r).1.rest, 2.0 * 0.1 * 0.2 / 2.0 * 100.0);
    }

    /// Kurp: halka parçasının alanı. Sağa genişletilen yolda dış ve iç kenar farklıdır.
    #[test]
    fn curve_and_pocket_by_closed_form() {
        let mut r = road(&[(0.0, 0.0, None), (300.0, 0.0, Some(100.0)), (300.0, 300.0, None)]);
        (r.layers, r.layer_slope) = (vec![layer(0.1, false, 0.0)], None);
        let (d, p) = of(&r);
        near(d.alignment.length, 400.0 + 50.0 * PI);
        near(p.layers[0].area, 400.0 * 7.0 + (103.5f64.powi(2) - 96.5f64.powi(2)) * PI / 4.0);
        // sola dönen kurbun dışında, baştan sona 2 m ek şerit
        r.lane_changes = vec![LaneChange { width: [0.0, 2.0], s0: 0.0, s1: 1000.0, taper: [None; 2] }];
        near(of(&r).1.layers[0].area, 400.0 * 9.0 + (105.5f64.powi(2) - 96.5f64.powi(2)) * PI / 4.0);
        // düzde cep: iki kama ve arası
        r.lane_changes = vec![LaneChange { width: [3.0, 0.0], s0: 50.0, s1: 80.0, taper: [Some(20.0), Some(40.0)] }];
        near(of(&r).1.layers[0].area - p.layers[0].area, 3.0 * (30.0 + 10.0 + 20.0));
    }

    /// Kurp genişletmesi, klotoid ve bölünmüş yol: 1 cm'lik şeritlerin toplamı.
    #[test]
    fn agrees_with_thin_slices() {
        let mut r = road(&[(0.0, 0.0, None), (300.0, 0.0, Some(120.0)), (400.0, 300.0, None)]);
        (r.pis[1].ls, r.widening, r.speed, r.median) = (Some(50.0), true, Some(60.0), Some(2.0));
        let (d, p) = of(&r);
        let n = (d.alignment.length / 0.01) as usize;
        let ds = d.alignment.length / n as f64;
        let mut area = 0.0;
        for i in 0..n {
            let s = (i as f64 + 0.5) * ds;
            let k = d.alignment.at(s).k;
            for (q, sign) in d.sides(s).iter().zip([-1.0, 1.0]) {
                let w = 3.5 + q.widening;
                area += w * (1.0 + sign * k * (2.0 + w / 2.0)) * ds;
            }
        }
        assert!((area - p.layers[0].area).abs() < 1e-3, "{area} {}", p.layers[0].area);
    }
}
