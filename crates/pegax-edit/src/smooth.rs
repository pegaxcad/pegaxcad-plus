//! Elips ve eğri (SPLINE): kesme, bölme ve öteleme parametreyle yapılır; sonuç aynı türdendir.

use crate::prims::{dist, El, Prim, P2, P3};
use crate::Fault;
use pegax_geom::math::{cos, hypot, sin};
use pegax_geom::Nurbs;
use pegax_model::document::{curve, curve_data};
use pegax_model::{Entity, Kind};
use std::f64::consts::TAU;

/// Ötelenen eğrinin gerçeğinden sapması, m.
const OFFSET: f64 = 1e-7;
/// Ötelenen eğrinin en çok parçası.
const PIECES: usize = 20_000;

pub enum Smooth {
    /// merkez xyz, büyük eksen xyz, oran, başlangıç, bitiş (bitiş > başlangıç)
    Ellipse([f64; 9]),
    Spline(Nurbs, bool),
}

impl Smooth {
    /// Dünya koordinatındaki nesneden.
    pub fn of(e: &Entity) -> Option<Smooth> {
        match e.kind {
            Kind::Ellipse => {
                let mut f: [f64; 9] = e.f[..].try_into().ok()?;
                if f[8] <= f[7] {
                    f[8] += TAU * ((f[7] - f[8]) / TAU).floor() + TAU;
                }
                (hypot(f[3], f[4]) > 0.0 && f[6] > 0.0).then_some(Smooth::Ellipse(f))
            }
            Kind::Spline => curve(&e.f, &e.i).map(|c| Smooth::Spline(c, e.i[0] & 1 != 0)),
            _ => None,
        }
    }
    pub fn domain(&self) -> [f64; 2] {
        match self {
            Smooth::Ellipse(f) => [f[7], f[8]],
            Smooth::Spline(c, _) => c.domain(),
        }
    }
    pub fn closed(&self) -> bool {
        match self {
            Smooth::Ellipse(f) => (f[8] - f[7] - TAU).abs() < 1e-9,
            Smooth::Spline(c, closed) => {
                let [a, b] = c.domain();
                *closed && dist(self.at(a), self.at(b)) < 1e-6
            }
        }
    }
    /// Yer, birinci ve ikinci türev.
    pub fn derivatives(&self, u: f64) -> (P3, P2, P2) {
        match self {
            Smooth::Ellipse(f) => {
                let (c, s) = (cos(u), sin(u));
                let (a, b) = ([f[3], f[4]], [-f[6] * f[4], f[6] * f[3]]);
                let mix = |p: f64, q: f64| [0, 1].map(|k| a[k] * p + b[k] * q);
                let d = mix(c, s);
                ([f[0] + d[0], f[1] + d[1], f[2]], mix(-s, c), mix(-c, -s))
            }
            Smooth::Spline(c, _) => c.derivatives(u),
        }
    }
    pub fn at(&self, u: f64) -> P2 {
        let p = self.derivatives(u).0;
        [p[0], p[1]]
    }
    /// Üzerindeki sık noktalar: parametre, yer.
    pub fn samples(&self, turn: f64) -> Vec<(f64, P2)> {
        match self {
            Smooth::Ellipse(f) => {
                let n = (((f[8] - f[7]) / turn).ceil() as usize).clamp(8, 100_000);
                (0..=n).map(|k| f[7] + (f[8] - f[7]) * k as f64 / n as f64).map(|u| (u, self.at(u))).collect()
            }
            Smooth::Spline(c, _) => c.flatten(turn).into_iter().map(|(u, p)| (u, [p[0], p[1]])).collect(),
        }
    }
    /// En yakın yerin parametresi ve uzaklığı.
    pub fn nearest(&self, p: P2) -> (f64, f64) {
        let s = self.samples(0.05);
        let each = s.windows(2).map(|w| {
            let t = El::Seg(w[0].1, w[1].1).nearest(p);
            (w[0].0 + (w[1].0 - w[0].0) * t, dist(p, El::Seg(w[0].1, w[1].1).at(t)))
        });
        let mut u = each.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(self.domain()[0], |b| b.0);
        let [a, b] = self.domain();
        let ring = self.closed();
        for _ in 0..20 {
            let (q, d, e) = self.derivatives(u);
            let v = [q[0] - p[0], q[1] - p[1]];
            let (g, h) = (v[0] * d[0] + v[1] * d[1], d[0] * d[0] + d[1] * d[1] + v[0] * e[0] + v[1] * e[1]);
            let h = if h > 0.0 { h } else { d[0] * d[0] + d[1] * d[1] };
            // kapalıda dikme ayağı başlangıcın öbür yanında olabilir
            let next = match u - g / h {
                n if ring && n < a => (n + b - a).max(a),
                n if ring && n > b => (n + a - b).min(b),
                n => n.clamp(a, b),
            };
            let done = (next - u).abs() <= 1e-15 * (b - a);
            u = next;
            if done || h == 0.0 {
                break;
            }
        }
        (u, dist(p, self.at(u)))
    }
    /// Ötekilerle kesiştiği yerler, sıralı.
    pub fn cuts(&self, others: &[Prim]) -> Vec<f64> {
        let s = self.samples(0.02);
        let mut out: Vec<f64> = vec![];
        for p in others {
            let Prim::Curve { el, .. } = p else { continue };
            // taşıyan doğruya ya da çembere işaretli uzaklık
            let far = |q: P2| match el {
                El::Seg(a, b) => ((b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])) / dist(*a, *b).max(1e-300),
                El::Arc(k) => dist(q, k.c) - k.r,
            };
            for w in s.windows(2) {
                let (mut lo, mut hi) = (w[0].0, w[1].0);
                let (fa, fb) = (far(w[0].1), far(w[1].1));
                if (fa > 0.0) == (fb > 0.0) && fa != 0.0 {
                    continue;
                }
                for _ in 0..80 {
                    let m = (lo + hi) / 2.0;
                    if (far(self.at(m)) > 0.0) == (fa > 0.0) {
                        lo = m;
                    } else {
                        hi = m;
                    }
                }
                let u = (lo + hi) / 2.0;
                let q = self.at(u);
                if dist(el.at(el.nearest(q)), q) < 1e-7 {
                    out.push(u);
                }
            }
        }
        out.sort_by(f64::total_cmp);
        let [a, b] = self.domain();
        out.dedup_by(|x, y| (*x - *y).abs() < 1e-9 * (b - a));
        out
    }
    /// `u0`–`u1` arası; kapalıda `u1 <= u0` başlangıçtan geçer. Başlangıçtan geçen SPLINE iki parça olur.
    pub fn part(&self, u0: f64, u1: f64, like: &Entity) -> Vec<Entity> {
        let [a, b] = self.domain();
        match self {
            Smooth::Ellipse(f) => {
                let end = if u1 > u0 { u1 } else { u1 + TAU };
                let mut g = f.to_vec();
                (g[7], g[8]) = if self.closed() { (u0.rem_euclid(TAU), u0.rem_euclid(TAU) + end - u0) } else { (u0, end) };
                if end - u0 > 1e-12 {
                    vec![like.like(Kind::Ellipse, g, vec![])]
                } else {
                    vec![]
                }
            }
            Smooth::Spline(c, _) => {
                let ranges = if u1 > u0 { vec![(u0, u1)] } else { vec![(u0, b), (a, u1)] };
                ranges.into_iter().filter_map(|(p, q)| c.part(p, q)).map(|c| spline(&c, &[], false, like)).collect()
            }
        }
    }
    pub fn trim(&self, at: P2, others: &[Prim], like: &Entity) -> Result<Vec<Entity>, Fault> {
        let u = self.nearest(at).0;
        let [a, b] = self.domain();
        let eps = 1e-9 * (b - a);
        let cuts: Vec<f64> = self.cuts(others).into_iter().filter(|c| self.closed() || *c > a + eps && *c < b - eps).collect();
        let before = cuts.iter().rev().find(|c| **c < u).copied();
        let after = cuts.iter().find(|c| **c > u).copied();
        if self.closed() {
            if cuts.len() < 2 {
                return Err(Fault::NoIntersection);
            }
            return Ok(self.part(after.unwrap_or(cuts[0]), before.unwrap_or(cuts[cuts.len() - 1]), like));
        }
        if before.is_none() && after.is_none() {
            return Err(Fault::NoIntersection);
        }
        let mut out = before.map_or(vec![], |c| self.part(a, c, like));
        out.extend(after.map_or(vec![], |c| self.part(c, b, like)));
        Ok(out)
    }
    /// İki yer arasını çıkarır; tek yerde böler.
    pub fn split(&self, p: P2, q: P2, like: &Entity) -> Result<Vec<Entity>, Fault> {
        let [a, b] = self.domain();
        let (u, v) = (self.nearest(p).0, self.nearest(q).0);
        if self.closed() {
            return if u == v { Err(Fault::Unsupported) } else { Ok(self.part(v, u, like)) };
        }
        let (u, v) = (u.min(v), u.max(v));
        let mut out = if u > a { self.part(a, u, like) } else { vec![] };
        if v < b {
            out.extend(self.part(v, b, like));
        }
        if out.is_empty() || (u == v && out.len() < 2) {
            return Err(Fault::NoIntersection);
        }
        Ok(out)
    }

    /// Yolun solunda mı?
    pub fn left(&self, p: P2) -> bool {
        let (q, d, _) = self.derivatives(self.nearest(p).0);
        d[0] * (p[1] - q[1]) - d[1] * (p[0] - q[0]) > 0.0
    }
    /// `d` kadar sola paralel eğri; gerçek paralelden sapması [`OFFSET`]'i aşmaz. Eğrilik yarıçapından büyük öteleme sığmaz.
    pub fn offset(&self, d: f64, like: &Entity) -> Result<Entity, Fault> {
        // paralelin yeri ve türevi
        let at = |u: f64, side: f64| -> Result<(P3, P2), Fault> {
            let (p, a, b) = self.derivatives(u + side);
            let l = hypot(a[0], a[1]);
            if l == 0.0 {
                return Err(Fault::Unsupported);
            }
            let k = 1.0 - d * (a[0] * b[1] - a[1] * b[0]) / (l * l * l);
            if k <= 1e-6 {
                return Err(Fault::TooLarge);
            }
            Ok(([p[0] - a[1] / l * d, p[1] + a[0] / l * d, p[2]], [a[0] * k, a[1] * k]))
        };
        let [first, last] = self.domain();
        let mut stops = match self {
            Smooth::Ellipse(_) => (0..=8).map(|k| first + (last - first) * k as f64 / 8.0).collect(),
            Smooth::Spline(c, _) => c.breaks(),
        };
        stops[0] = first;
        let (mut t, mut p, mut m) = (vec![], vec![], vec![]);
        let mut push = |u: f64, v: (P3, P2)| {
            t.push(u);
            p.push(v.0);
            m.push(v.1);
        };
        push(first, at(first, 0.0)?);
        let mut stack: Vec<(f64, f64)> = stops.windows(2).rev().map(|w| (w[0], w[1])).collect();
        let mut n = 0;
        while let Some((u, v)) = stack.pop() {
            let (a, b) = (at(u, 0.0)?, at(v, 0.0)?);
            let h = v - u;
            let hermite = |s: f64| {
                let (s2, s3) = (s * s, s * s * s);
                [0, 1].map(|k| {
                    (2.0 * s3 - 3.0 * s2 + 1.0) * a.0[k]
                        + (s3 - 2.0 * s2 + s) * h * a.1[k]
                        + (3.0 * s2 - 2.0 * s3) * b.0[k]
                        + (s3 - s2) * h * b.1[k]
                })
            };
            let mut worst: f64 = 0.0;
            for s in [0.25, 0.5, 0.75] {
                let q = at(u + h * s, 0.0)?.0;
                worst = worst.max(dist(hermite(s), [q[0], q[1]]));
            }
            n += 1;
            if worst > OFFSET && n < PIECES && h > 1e-9 * (last - first) {
                let c = u + h / 2.0;
                stack.extend([(c, v), (u, c)]);
            } else {
                push(v, b);
            }
        }
        let c = Nurbs::hermite(&t, &p, &m).ok_or(Fault::Unsupported)?;
        Ok(spline(&c, &[], self.closed(), like))
    }
    pub fn length(&self) -> f64 {
        self.samples(0.005).windows(2).map(|w| dist(w[0].1, w[1].1)).sum()
    }
}

/// Eğri nesnesi.
pub fn spline(c: &Nurbs, fit: &[P3], closed: bool, like: &Entity) -> Entity {
    let (f, i) = curve_data(c, fit, closed);
    like.like(Kind::Spline, f, i)
}
