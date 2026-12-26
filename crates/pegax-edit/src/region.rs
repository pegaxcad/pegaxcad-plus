//! Seçim alanı: kement, çit, sorgudaki parsel. Sınırı doğru ve yaylardır; nesneyle ilgisi kesin geometriden bulunur.

use crate::index::{grown, meets, Index};
use crate::prims::{dist, inside, Arc, Box4, El, Prim, EMPTY, P2, P3};
use crate::track::Track;
use pegax_geom::math::atan2;
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Bundan yakın olan sınırın üstündedir, m.
pub const ON: f64 = 1e-6;

/// Çitin şekli; kabarıklık, köşeden sonraki kenarındır.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Fence {
    /// köşeler: x, y, kabarıklık
    Polygon {
        points: Vec<P3>,
    },
    Circle {
        c: P2,
        r: f64,
    },
    /// açık çizgi: yalnız kestiği nesneler
    Line {
        points: Vec<P3>,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FenceMode {
    /// bütünüyle içindekiler
    #[default]
    Inside,
    /// değenler de
    Crossing,
    /// değenler; iş yalnız içeride kalan parçalarına
    Clip,
    /// hiç değmeyenler
    Outside,
    /// bütünüyle içinde olmayanlar
    OutsideCrossing,
    /// bütünüyle içinde olmayanlar; iş yalnız dışarıda kalan parçalarına
    OutsideClip,
}
impl FenceMode {
    pub fn clips(self) -> bool {
        matches!(self, FenceMode::Clip | FenceMode::OutsideClip)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    In,
    On,
    Out,
}

/// Nesnenin alanla ilgisi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Relation {
    /// bütünüyle içinde (sınırın üstü içeriden sayılır)
    pub inside: bool,
    /// ortak noktası var
    pub touches: bool,
}

pub struct Region {
    pub els: Vec<El>,
    closed: bool,
    pub bounds: Box4,
    /// kenarların kutuları
    edges: Index,
}

fn box_of(e: &El) -> Box4 {
    let mut b = EMPTY;
    e.grow(&mut b);
    b
}

impl Region {
    pub fn new(els: Vec<El>, closed: bool) -> Option<Region> {
        let edges: Index = els.iter().map(box_of).collect();
        let mut bounds = EMPTY;
        els.iter().for_each(|e| e.grow(&mut bounds));
        (bounds[0] <= bounds[2]).then_some(Region { els, closed, bounds, edges })
    }
    pub fn of(f: &Fence) -> Option<Region> {
        let path = |v: &[P3], closed: bool| {
            let n = v.len();
            let mut els = vec![];
            for i in 0..if closed { n } else { n.saturating_sub(1) } {
                let (a, b) = (v[i], v[(i + 1) % n]);
                let (p, q) = ([a[0], a[1]], [b[0], b[1]]);
                if p != q {
                    els.push(if a[2].abs() > 1e-9 { El::Arc(Arc::bulge(p, q, a[2])) } else { El::Seg(p, q) });
                }
            }
            els
        };
        let whole = |v: &[P3]| v.iter().flatten().all(|v| v.is_finite());
        match f {
            Fence::Polygon { points } if points.len() > 1 && whole(points) => {
                let els = path(points, true);
                // iki köşe ancak yayla alan olur
                (els.len() > 2 || els.iter().any(|e| matches!(e, El::Arc(_)))).then(|| Region::new(els, true))?
            }
            Fence::Line { points } if whole(points) => Region::new(path(points, false), false),
            Fence::Circle { c, r } if *r > 0.0 && c[0].is_finite() && c[1].is_finite() && r.is_finite() => {
                Region::new(vec![El::Arc(Arc { c: *c, r: *r, start: 0.0, sweep: TAU })], true)
            }
            _ => None,
        }
    }
    pub fn of_track(t: &Track) -> Option<Region> {
        Region::new(t.els.clone(), t.closed)
    }
    pub fn is_closed(&self) -> bool {
        self.closed
    }
    pub fn area(&self) -> f64 {
        if !self.closed {
            return 0.0;
        }
        Track { els: self.els.clone(), closed: true, ..Default::default() }.area().abs()
    }

    /// Kutuya `d`'den yakın olabilecek kenarlar.
    fn around(&self, b: &Box4, d: f64) -> Vec<El> {
        let b = grown(b, d);
        if self.els.len() <= 32 {
            return self.els.iter().enumerate().filter(|(i, _)| meets(self.edges.get(*i as u32), &b)).map(|(_, e)| *e).collect();
        }
        self.edges.query(&b).into_iter().map(|i| self.els[i as usize]).collect()
    }
    pub fn side(&self, p: P2) -> Side {
        let near = self.around(&[p[0], p[1], p[0], p[1]], ON);
        if near.iter().any(|e| dist(p, e.at(e.nearest(p))) <= ON) {
            return Side::On;
        }
        self.half(p)
    }
    /// Sınırın üstünde olmadığı bilinen noktanın yanı.
    fn half(&self, p: P2) -> Side {
        if !self.closed || p[0] < self.bounds[0] || p[0] > self.bounds[2] || p[1] < self.bounds[1] || p[1] > self.bounds[3] {
            return Side::Out;
        }
        let mut c = false;
        for e in &self.els {
            let (q, r) = (e.at(0.0), e.at(1.0));
            if let El::Arc(a) = e {
                // yay ile kirişi arasındaki parça çift–tek sayımını çevirir
                let round = dist(p, a.c) < a.r;
                if a.full() {
                    c ^= round;
                    continue;
                }
                let side = (r[0] - q[0]) * (p[1] - q[1]) - (r[1] - q[1]) * (p[0] - q[0]);
                c ^= round && side * a.sweep < 0.0;
            }
            if (q[1] > p[1]) != (r[1] > p[1]) && p[0] < (r[0] - q[0]) * (p[1] - q[1]) / (r[1] - q[1]) + q[0] {
                c = !c;
            }
        }
        if c {
            Side::In
        } else {
            Side::Out
        }
    }

    /// Elemanın sınırla karşılaştığı yerler, 0–1 arasında ve sıralı; uçlar hariç. İkinci değer: sınıra değiyor mu.
    pub fn cuts(&self, e: &El) -> (Vec<f64>, bool) {
        let near = self.around(&box_of(e), ON);
        if near.is_empty() {
            return (vec![], false);
        }
        let l = e.length().max(ON);
        let mut out = vec![];
        let mut touch = false;
        for o in &near {
            let lo = o.length().max(ON);
            for (s, t) in e.meets(o) {
                let on = |e: &El, t: f64, l: f64| match e {
                    El::Arc(k) if t > 1.0 && (TAU / k.sweep.abs() - t) * l <= ON => Some(0.0),
                    _ => (-ON / l..=1.0 + ON / l).contains(&t).then(|| t.clamp(0.0, 1.0)),
                };
                if let (Some(s), Some(_)) = (on(e, s, l), on(o, t, lo)) {
                    out.push(s);
                    touch = true;
                }
            }
            // üst üste binen parçalar sınırın köşesinde ayrılır
            for v in [o.at(0.0), o.at(1.0)] {
                let t = e.nearest(v);
                if dist(v, e.at(t)) <= ON {
                    out.push(t);
                    touch = true;
                }
            }
            for v in [e.at(0.0), e.at(1.0)] {
                touch |= dist(v, o.at(o.nearest(v))) <= ON;
            }
        }
        out.retain(|t| t * l > ON && (1.0 - t) * l > ON);
        out.sort_by(f64::total_cmp);
        out.dedup_by(|a, b| (*a - *b) * l <= ON);
        (out, touch)
    }

    pub fn relation(&self, list: &[Prim]) -> Relation {
        let (mut within, mut out, mut touch) = (false, false, false);
        let mut see = |s: Side| match s {
            Side::In => within = true,
            Side::On => (within, touch) = (true, true),
            Side::Out => out = true,
        };
        let mut meets_edge = false;
        let mut curve = |e: &El, see: &mut dyn FnMut(Side)| {
            let (cuts, touched) = self.cuts(e);
            meets_edge |= touched;
            if !touched {
                return see(self.half(e.at(0.5)));
            }
            let ends: Vec<f64> = std::iter::once(0.0).chain(cuts).chain([1.0]).collect();
            ends.windows(2).for_each(|w| see(self.side(e.at((w[0] + w[1]) / 2.0))));
        };
        let mut over = false;
        for p in list {
            match p {
                Prim::Curve { el, .. } => curve(el, &mut see),
                Prim::Node { p, .. } => see(self.side([p[0], p[1]])),
                Prim::Area(a) => {
                    (0..a.len()).for_each(|i| curve(&El::Seg(a[i], a[(i + 1) % a.len()]), &mut see));
                    // seçim alanı dolgunun içinde kalabilir
                    over |= inside(a, self.els[0].at(0.0));
                }
            }
        }
        Relation { inside: within && !out, touches: within || touch || meets_edge || over }
    }

    /// Nesnenin alana uzaklığı; `limit`'ten uzaksa yok. Alanın içi ve değen nesne 0.
    pub fn gap(&self, list: &[Prim], limit: f64) -> Option<f64> {
        let mut best = f64::INFINITY;
        let mut one = |e: &El| {
            for o in self.around(&box_of(e), limit) {
                best = best.min(gap(e, &o));
            }
        };
        for p in list {
            match p {
                Prim::Curve { el, .. } => one(el),
                Prim::Node { p, .. } => one(&El::Seg([p[0], p[1]], [p[0], p[1]])),
                Prim::Area(a) => (0..a.len()).for_each(|i| one(&El::Seg(a[i], a[(i + 1) % a.len()]))),
            }
        }
        if best > 0.0 && self.closed && self.relation(list).touches {
            best = 0.0;
        }
        (best <= limit).then_some(best)
    }
}

/// İki elemanın en kısa uzaklığı.
pub fn gap(a: &El, b: &El) -> f64 {
    let on = |t: f64| (0.0..=1.0).contains(&t);
    if a.meets(b).iter().any(|(s, t)| on(*s) && on(*t)) {
        return 0.0;
    }
    let to = |p: P2, e: &El| dist(p, e.at(e.nearest(p)));
    let mut d = to(a.at(0.0), b).min(to(a.at(1.0), b)).min(to(b.at(0.0), a)).min(to(b.at(1.0), a));
    // yayda en yakın yer uçta değilse merkezle öteki arasındaki dikin üstündedir
    for (x, y) in [(a, b), (b, a)] {
        let El::Arc(k) = x else { continue };
        let q = match y {
            El::Seg(..) => y.at(y.nearest(k.c)),
            El::Arc(o) => o.c,
        };
        let u = atan2(q[1] - k.c[1], q[0] - k.c[0]);
        for u in [u, u + std::f64::consts::PI] {
            let t = k.param(u);
            if on(t) {
                d = d.min(to(k.at(t), y));
            }
        }
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(c: P2, r: f64, start: f64, sweep: f64) -> El {
        El::Arc(Arc { c, r, start, sweep })
    }

    #[test]
    fn gaps_between_elements() {
        let s = |a, b| El::Seg(a, b);
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a} {b}");
        near(gap(&s([0.0, 0.0], [10.0, 0.0]), &s([5.0, 3.0], [5.0, 9.0])), 3.0);
        near(gap(&s([0.0, 0.0], [10.0, 0.0]), &s([5.0, -3.0], [5.0, 9.0])), 0.0);
        near(gap(&s([0.0, 0.0], [10.0, 0.0]), &arc([5.0, 8.0], 2.0, 0.0, TAU)), 6.0);
        // iç içe ve ayrık daireler
        near(gap(&arc([0.0, 0.0], 10.0, 0.0, TAU), &arc([3.0, 0.0], 2.0, 0.0, TAU)), 5.0);
        near(gap(&arc([0.0, 0.0], 1.0, 0.0, TAU), &arc([10.0, 0.0], 2.0, 0.0, TAU)), 7.0);
        // en yakın yeri kesik olan yayda uçlar
        near(gap(&arc([0.0, 0.0], 1.0, TAU / 4.0, TAU / 2.0), &s([5.0, -1.0], [5.0, 1.0])), 5.0);
    }

    #[test]
    fn sides_with_arcs() {
        // sağ kenarı dışa, sol kenarı içe yarım daire
        let r =
            Region::of(&Fence::Polygon { points: vec![[0.0, 0.0, 0.0], [10.0, 0.0, 1.0], [10.0, 10.0, 0.0], [0.0, 10.0, -1.0]] }).unwrap();
        for (p, side) in [
            ([14.0, 5.0], Side::In),
            ([15.5, 5.0], Side::Out),
            ([4.0, 5.0], Side::Out),
            ([5.5, 5.0], Side::In),
            ([15.0, 5.0], Side::On),
            ([1.0, 0.5], Side::Out),
            ([3.0, 0.5], Side::In),
        ] {
            assert_eq!(r.side(p), side, "{p:?}");
        }
        assert!((r.area() - 100.0).abs() < 1e-9);
        assert_eq!(Region::of(&Fence::Circle { c: [0.0; 2], r: 2.0 }).unwrap().side([1.0, 1.0]), Side::In);
        assert!(Region::of(&Fence::Polygon { points: vec![[0.0; 3], [1.0, 0.0, 0.0]] }).is_none());
    }
}
