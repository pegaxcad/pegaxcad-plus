//! Çokgenler: alan, ağırlık merkezi, küme işlemleri. Yaylar önce kirişlere bölünür ([`Arcs::flatten`]), sonuçta aynı daireye
//! düşen kirişler yeniden yaya toplanır ([`Arcs::curved`]); böylece yaylı parselin alanı kesindir.

use crate::P2;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::overlay::{FloatOverlay, OverlayOptions};
use pegax_geom::math::{atan, atan2, cos, hypot, sin};
use std::f64::consts::{PI, TAU};

/// Kapalı halka; son köşe ilkini yinelemez.
pub type Ring = Vec<P2>;
/// Kutu: x0, y0, x1, y1.
pub type Box4 = [f64; 4];

/// İlk halka dış sınırdır (saat yönünün tersine), ötekiler adalardır (saat yönünde).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape(pub Vec<Ring>);

/// Halkanın işaretli alanı; saat yönünün tersi artıdır. Büyük koordinatta basamak yitmesin diye ilk köşeye göre hesaplanır.
pub fn area(r: &[P2]) -> f64 {
    let Some(&o) = r.first() else { return 0.0 };
    r.windows(2).map(|w| (w[0][0] - o[0]) * (w[1][1] - o[1]) - (w[1][0] - o[0]) * (w[0][1] - o[1])).sum::<f64>() / 2.0
}

pub fn inside(r: &[P2], p: P2) -> bool {
    let mut odd = false;
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            odd = !odd;
        }
    }
    odd
}

impl Shape {
    /// Halkaların yönünü düzeltir; alanı olmayan halkalar atılır.
    pub fn new(mut rings: Vec<Ring>) -> Option<Shape> {
        rings.iter_mut().for_each(|r| {
            r.dedup();
            while r.len() > 1 && r[0] == r[r.len() - 1] {
                r.pop();
            }
        });
        let outer = rings.first().map_or(0.0, |r| area(r));
        if outer == 0.0 || !outer.is_finite() {
            return None;
        }
        rings.retain(|r| area(r) != 0.0);
        rings.iter_mut().enumerate().for_each(|(i, r)| {
            if (area(r) > 0.0) != (i == 0) {
                r.reverse();
            }
        });
        Some(Shape(rings))
    }
    pub fn area(&self) -> f64 {
        self.0.iter().map(|r| area(r)).sum()
    }
    pub fn contains(&self, p: P2) -> bool {
        self.0.iter().filter(|r| inside(r, p)).count() % 2 == 1
    }
    pub fn bounds(&self) -> Box4 {
        self.0[0].iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
            [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
        })
    }
    pub fn centroid(&self) -> P2 {
        let o = self.0[0][0];
        let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
        for r in &self.0 {
            for i in 0..r.len() {
                let (p, q) = (r[i], r[(i + 1) % r.len()]);
                let (p, q) = ([p[0] - o[0], p[1] - o[1]], [q[0] - o[0], q[1] - o[1]]);
                let c = p[0] * q[1] - q[0] * p[1];
                a += c;
                x += (p[0] + q[0]) * c;
                y += (p[1] + q[1]) * c;
            }
        }
        [o[0] + x / (3.0 * a), o[1] + y / (3.0 * a)]
    }
    /// Yazının konacağı yer: ağırlık merkezi, dışarıdaysa onun hizasındaki en uzun iç parçanın ortası.
    pub fn label(&self) -> P2 {
        let c = self.centroid();
        if self.contains(c) {
            return c;
        }
        let b = self.bounds();
        // yatay hiza köşeden geçmesin
        let y = c[1].clamp(b[1], b[3]) + (b[3] - b[1]) * 1e-7;
        let mut x: Vec<f64> = vec![];
        for r in &self.0 {
            for i in 0..r.len() {
                let (p, q) = (r[i], r[(i + 1) % r.len()]);
                if (p[1] > y) != (q[1] > y) {
                    x.push(p[0] + (y - p[1]) / (q[1] - p[1]) * (q[0] - p[0]));
                }
            }
        }
        x.sort_by(f64::total_cmp);
        let best = x.as_chunks::<2>().0.iter().max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])));
        best.map_or(c, |s| [(s[0] + s[1]) / 2.0, y])
    }
}

pub fn apart(a: &Box4, b: &Box4) -> bool {
    a[0] > b[2] || b[0] > a[2] || a[1] > b[3] || b[1] > a[3]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Union,
    Both,
    /// ilkinde olup ikincisinde olmayan
    Minus,
}

/// Küme işlemi. Koordinatlar yerel başlangıca göre 64 bit tam sayı ızgarasında kesiştirilir; köşeler mikrondan iyi korunur.
/// Doğru üzerindeki köşeler (parsel kırıkları) kalır.
pub fn overlay(a: &[Shape], b: &[Shape], op: Op) -> Vec<Shape> {
    let Some(o) = a.iter().chain(b).flat_map(|s| s.0.first()?.first()).next().copied() else { return vec![] };
    let local = |s: &[Shape]| -> Vec<Vec<Ring>> {
        s.iter().map(|s| s.0.iter().map(|r| r.iter().map(|p| [p[0] - o[0], p[1] - o[1]]).collect()).collect()).collect()
    };
    let rule = match op {
        Op::Union => OverlayRule::Union,
        Op::Both => OverlayRule::Intersect,
        Op::Minus => OverlayRule::Difference,
    };
    let mut options = OverlayOptions::<f64, i64>::default();
    options.preserve_input_collinear = true;
    options.preserve_output_collinear = true;
    let out = FloatOverlay::<P2, i64>::from_subj_and_clip_custom(&local(a), &local(b), options, Default::default())
        .overlay(rule, FillRule::NonZero);
    let back = |r: Ring| r.into_iter().map(|p| [p[0] + o[0], p[1] + o[1]]).collect();
    out.into_iter().filter_map(|s| Shape::new(s.into_iter().map(back).collect())).collect()
}

/// Ortak alan; kutuları ayrıksa hesap yapılmaz.
pub fn common(a: &Shape, b: &Shape) -> Vec<Shape> {
    if apart(&a.bounds(), &b.bounds()) {
        return vec![];
    }
    overlay(std::slice::from_ref(a), std::slice::from_ref(b), Op::Both)
}

/// Komşu çokgenlerin `tol`'dan az kaçık köşelerini birleştirir, ötekinin kenarı üstündeki köşeyi o kenara da ekler; arada kıymık
/// kalmaz. İlk gelen köşe yerini korur.
pub fn knit(shapes: &mut [Shape], tol: f64) {
    let near = |a: P2, b: P2| hypot(a[0] - b[0], a[1] - b[1]) <= tol;
    let mut nodes: Vec<P2> = vec![];
    for p in shapes.iter_mut().flat_map(|s| &mut s.0).flatten() {
        match nodes.iter().find(|q| near(**q, *p)) {
            Some(q) => *p = *q,
            None => nodes.push(*p),
        }
    }
    for r in shapes.iter_mut().flat_map(|s| &mut s.0) {
        let mut out: Ring = vec![];
        for i in 0..r.len() {
            let (a, b) = (r[i], r[(i + 1) % r.len()]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = d[0] * d[0] + d[1] * d[1];
            out.push(a);
            if l == 0.0 {
                continue;
            }
            let mut on: Vec<(f64, P2)> = nodes
                .iter()
                .filter(|p| **p != a && **p != b)
                .filter_map(|p| {
                    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l;
                    (t > 0.0 && t < 1.0 && near(*p, [a[0] + d[0] * t, a[1] + d[1] * t])).then_some((t, *p))
                })
                .collect();
            on.sort_by(|p, q| p.0.total_cmp(&q.0));
            out.extend(on.into_iter().map(|p| p.1));
        }
        out.dedup();
        *r = out;
    }
}

/// Yayın kirişten en çok uzaklığı, m: 50 m'lik yayda alan hatası 0,002 m²'den azdır.
const SAG: f64 = 5e-5;

/// Kirişlere bölünmüş yayların daireleri.
#[derive(Clone, Debug, Default)]
pub struct Arcs(Vec<(P2, f64)>);

impl Arcs {
    /// (x, y, kabarıklık) köşelerinden çokgen halkası.
    pub fn flatten(&mut self, v: &[[f64; 3]]) -> Ring {
        let mut out = vec![];
        for i in 0..v.len() {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            out.push([a[0], a[1]]);
            let k = a[2];
            if k.abs() < 1e-9 || a[..2] == b[..2] {
                continue;
            }
            let h = (1.0 - k * k) / (4.0 * k);
            let c = [(a[0] + b[0]) / 2.0 - (b[1] - a[1]) * h, (a[1] + b[1]) / 2.0 + (b[0] - a[0]) * h];
            let r = hypot(a[0] - c[0], a[1] - c[1]);
            let (start, sweep) = (atan2(a[1] - c[1], a[0] - c[0]), 4.0 * atan(k));
            let n = (sweep.abs() / (2.0 * (2.0 * SAG / r).sqrt()).min(PI / 8.0)).ceil().clamp(2.0, 2000.0);
            if !self.0.iter().any(|q| hypot(q.0[0] - c[0], q.0[1] - c[1]) < 1e-6 && (q.1 - r).abs() < 1e-6) {
                self.0.push((c, r));
            }
            for j in 1..n as usize {
                let t = start + sweep * j as f64 / n;
                out.push([c[0] + r * cos(t), c[1] + r * sin(t)]);
            }
        }
        out
    }
    /// Kirişin ya da kesilmiş kiriş parçasının dairesi: uçları ve ortası daireden kiriş payı kadar içeride olabilir.
    fn circle(&self, a: P2, b: P2) -> Option<usize> {
        self.0.iter().position(|&(c, r)| {
            let on = |p: P2| (-2e-6..SAG * 1.01).contains(&(r - hypot(p[0] - c[0], p[1] - c[1])));
            on(a) && on(b) && on([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
        })
    }
    /// Halkanın (x, y, kabarıklık) köşeleri; aynı dairedeki ardışık kirişler tek yaydır.
    pub fn curved(&self, r: &[P2]) -> Vec<[f64; 3]> {
        let n = r.len();
        let on: Vec<Option<usize>> = (0..n).map(|i| self.circle(r[i], r[(i + 1) % n])).collect();
        if on.iter().all(|o| o.is_none()) {
            return r.iter().map(|p| [p[0], p[1], 0.0]).collect();
        }
        // başlangıç bir yayın ortasında olmasın
        let first = (0..n).find(|&i| on[i] != on[(i + n - 1) % n]).unwrap_or(0);
        let mut out = vec![];
        let mut i = 0;
        // kirişin üstüne düşen kesim noktası daireye taşınır (en çok 0,05 mm)
        let place = |at: usize| {
            let p = r[at];
            on[at].or(on[(at + n - 1) % n]).map_or(p, |k| {
                let (c, q) = self.0[k];
                let d = hypot(p[0] - c[0], p[1] - c[1]);
                [c[0] + (p[0] - c[0]) / d * q, c[1] + (p[1] - c[1]) / d * q]
            })
        };
        while i < n {
            let at = (first + i) % n;
            let p = place(at);
            let Some(k) = on[at] else {
                out.push([p[0], p[1], 0.0]);
                i += 1;
                continue;
            };
            let (c, _) = self.0[k];
            let angle = |p: P2| atan2(p[1] - c[1], p[0] - c[0]);
            let mut sweep = 0f64;
            let mut j = i;
            // kabarıklık yarım daireyi aşmasın
            while j < n && on[(first + j) % n] == Some(k) && sweep.abs() < PI * 0.9 {
                let d = angle(r[(first + j + 1) % n]) - angle(r[(first + j) % n]);
                let d = d - TAU * (d / TAU).round();
                if d * sweep < 0.0 {
                    break;
                }
                sweep += d;
                j += 1;
            }
            let q = sweep / 4.0;
            out.push([p[0], p[1], sin(q) / cos(q)]);
            i = j;
        }
        out
    }
}

/// Kabarıklıklı halkanın kesin alanı.
pub fn curved_area(v: &[[f64; 3]]) -> f64 {
    let flat: Ring = v.iter().map(|p| [p[0], p[1]]).collect();
    let segment = |i: usize| {
        let (a, b, k) = (v[i], v[(i + 1) % v.len()], v[i][2]);
        if k == 0.0 {
            return 0.0;
        }
        let r = hypot(a[0] - b[0], a[1] - b[1]) * (1.0 + k * k) / (4.0 * k);
        let t = 4.0 * atan(k);
        r * r * (t - sin(t)) / 2.0
    };
    area(&flat) + (0..v.len()).map(segment).sum::<f64>()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, w: f64, h: f64) -> Shape {
        Shape::new(vec![vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]]]).unwrap()
    }

    #[test]
    fn sets_at_national_coordinates() {
        let (a, b) = (rect(465_000.0, 4_204_000.0, 100.0, 50.0), rect(465_060.123, 4_204_010.456, 100.0, 20.0));
        let sum = |s: Vec<Shape>| s.iter().map(Shape::area).sum::<f64>();
        let both = 39.877 * 20.0;
        for (op, want) in [(Op::Both, both), (Op::Minus, 5000.0 - both), (Op::Union, 7000.0 - both)] {
            assert!((sum(overlay(std::slice::from_ref(&a), std::slice::from_ref(&b), op)) - want).abs() < 1e-5, "{op:?}");
        }
        let hole = overlay(&[a], &[rect(465_010.0, 4_204_010.0, 5.0, 5.0)], Op::Minus);
        assert_eq!((hole.len(), hole[0].0.len()), (1, 2));
        assert!((hole[0].area() - 4975.0).abs() < 1e-6 && !hole[0].contains([465_012.0, 4_204_012.0]));
        assert!(common(&rect(0.0, 0.0, 1.0, 1.0), &rect(5.0, 0.0, 1.0, 1.0)).is_empty());
    }

    #[test]
    fn neighbours_are_knit() {
        let mut s = [rect(0.0, 0.0, 10.0, 10.0), rect(10.0004, 3.0, 10.0, 4.0)];
        assert_eq!(overlay(&s[..1], &s[1..], Op::Union).len(), 2);
        knit(&mut s, 0.001);
        let u = overlay(&s[..1], &s[1..], Op::Union);
        assert_eq!((u.len(), u[0].0.len()), (1, 1));
        assert!((u[0].area() - 140.0).abs() < 0.01);
    }

    #[test]
    fn arcs_survive_a_cut() {
        // yarıçapı 10 olan yarım daire başlıklı parsel; 20 × 30 + π·100/2
        let v = [[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 30.0, 1.0], [0.0, 30.0, 0.0]];
        let exact = 600.0 + PI * 50.0;
        assert!((curved_area(&v) - exact).abs() < 1e-9);
        let mut arcs = Arcs::default();
        let s = Shape::new(vec![arcs.flatten(&v)]).unwrap();
        assert!((s.area() - exact).abs() < 2e-3);
        let half = overlay(&[s], &[rect(-5.0, -5.0, 15.0, 100.0)], Op::Both);
        let c = arcs.curved(&half[0].0[0]);
        assert_eq!(c.len(), 4, "{c:?}");
        assert!((curved_area(&c) - exact / 2.0).abs() < 2e-3);
    }

    #[test]
    fn label_is_inside() {
        let u =
            Shape::new(vec![vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [8.0, 10.0], [8.0, 2.0], [2.0, 2.0], [2.0, 10.0], [0.0, 10.0]]])
                .unwrap();
        assert!(!u.contains(u.centroid()) && u.contains(u.label()));
        let c = rect(465_000.0, 4_204_000.0, 7.0, 3.0).centroid();
        assert!((c[0] - 465_003.5).abs() < 1e-9 && (c[1] - 4_204_001.5).abs() < 1e-9);
    }
}
