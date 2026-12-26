//! Yakalama: imlecin yanındaki kesin noktalar, öncelik sırasıyla.

use crate::prims::{self, dist, El, Prim, P2, P3};
use crate::track::Track;
use crate::{ops, Editor};
use pegax_geom::math::{atan2, cos, hypot, sin};
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SnapKind {
    End,
    Mid,
    Center,
    /// nokta nesnesi
    Node,
    Quadrant,
    Intersection,
    /// uzantıları kesişir, kendileri değmez
    Apparent,
    Perpendicular,
    Tangent,
    /// yazı ya da bloğun yerleştirme yeri
    Insertion,
    /// kapalı çizginin ağırlık merkezi
    Centroid,
    /// kapalı çizginin köşesi, alanın adıyla
    Corner,
    Nearest,
    /// yol ekseninde yuvarlak km (`pegax-project` verir)
    Station,
    /// yüzeyin üstü: yer imlecin, kot yüzeyin (`pegax-project` verir)
    Surface,
}
impl SnapKind {
    /// Öncelik kümesi: uç = kesişim = düğüm > merkez > orta > dik, teğet > en yakın.
    pub fn rank(self) -> u8 {
        use SnapKind::*;
        match self {
            End | Intersection | Node | Insertion | Corner | Station => 0,
            Center | Centroid => 1,
            Mid | Quadrant => 2,
            Perpendicular | Tangent | Apparent => 3,
            Nearest => 4,
            Surface => 5,
        }
    }
}

/// Kotun geldiği yer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Height {
    Object,
    Surface,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Snap {
    pub kind: SnapKind,
    pub x: f64,
    pub y: f64,
    /// yakalanan nesnenin o yerdeki kotu; kotsuzda 0
    pub z: f64,
    /// kot nereden alındı; kotsuzda yok
    pub from: Option<Height>,
    /// nesnenin o noktadaki doğrultusu, radyan; uçta dışarı doğru
    pub dir: Option<f64>,
    /// nokta numarası, parselin adı ve köşesi, km
    pub label: Option<String>,
}
impl Snap {
    pub fn new(kind: SnapKind, p: P3) -> Snap {
        Snap { kind, x: p[0], y: p[1], z: p[2], from: (p[2] != 0.0).then_some(Height::Object), dir: None, label: None }
    }
}

/// Ne aranıyor.
#[derive(Clone, Debug, Default)]
pub struct Seek<'a> {
    pub max: f64,
    /// çizilen hattın önceki noktası (dik, teğet)
    pub from: Option<P2>,
    pub visible: &'a [bool],
    /// açık türler; boşsa [`usual`]
    pub kinds: &'a [SnapKind],
    /// kullanıcının öncelik sırası; boşsa [`SnapKind::rank`]
    pub order: &'a [SnapKind],
    /// tek seferlik: yalnız bu tür, nesnenin herhangi bir yerine gelince de
    pub only: Option<SnapKind>,
}
impl Seek<'_> {
    pub fn wants(&self, k: SnapKind) -> bool {
        match self.only {
            Some(o) => o == k,
            None if self.kinds.is_empty() => usual(k),
            None => self.kinds.contains(&k),
        }
    }
    /// Türün sırası; küçük olan önce.
    pub fn rank(&self, k: SnapKind) -> usize {
        self.order.iter().position(|o| *o == k).unwrap_or(self.order.len() + k.rank() as usize)
    }
}
/// Ayar verilmeyince açık olanlar.
pub fn usual(k: SnapKind) -> bool {
    use SnapKind::*;
    !matches!(k, Apparent | Tangent | Centroid | Corner | Station | Surface)
}

/// Kesişimi aranacak en çok parça.
const PRIMS: usize = 400;
/// Tab ile gezilen en çok aday.
const LIMIT: usize = 12;
/// Görünen kesişimde bakılan çevre, yakalama yarıçapı.
const WIDE: f64 = 12.0;

/// Kapalı çizginin ağırlık merkezi; yaylar kesin.
pub fn mass_center(t: &Track) -> Option<P2> {
    let o = t.els[0].at(0.0);
    let (mut area, mut m) = (0.0, [0.0; 2]);
    for e in &t.els {
        let (p, q) = (e.at(0.0), e.at(1.0));
        let (p, q) = ([p[0] - o[0], p[1] - o[1]], [q[0] - o[0], q[1] - o[1]]);
        let c = (p[0] * q[1] - q[0] * p[1]) / 2.0;
        area += c;
        (m[0], m[1]) = (m[0] + c * (p[0] + q[0]) / 3.0, m[1] + c * (p[1] + q[1]) / 3.0);
        if let El::Arc(a) = e {
            // kiriş ile yay arası: alanı r²(θ − sin θ)/2, merkezden uzaklığı 4r sin³(θ/2) / 3(θ − sin θ)
            let w = a.sweep.abs();
            let s = a.r * a.r * (w - sin(w)) / 2.0 * a.sweep.signum();
            let half = sin(w / 2.0);
            let d = 2.0 * a.r * a.r * a.r * half * half * half / 3.0 * a.sweep.signum();
            let u = a.start + a.sweep / 2.0;
            area += s;
            (m[0], m[1]) = (m[0] + s * (a.c[0] - o[0]) + d * cos(u), m[1] + s * (a.c[1] - o[1]) + d * sin(u));
        }
    }
    (area.abs() > 1e-12).then(|| [o[0] + m[0] / area, o[1] + m[1] / area])
}

/// Dış noktadan çembere değen doğruların değdiği yerler.
fn tangents(o: P2, c: P2, r: f64) -> Vec<P2> {
    let d = dist(o, c);
    if d <= r {
        return vec![];
    }
    let u = atan2(o[1] - c[1], o[0] - c[0]);
    let (h, k) = (r * r / d, r * ((d - r) * (d + r)).sqrt() / d);
    [k, -k].map(|k| [c[0] + h * cos(u) - k * sin(u), c[1] + h * sin(u) + k * cos(u)]).to_vec()
}

fn heading(el: &El, t: f64) -> f64 {
    match el {
        El::Seg(a, b) => atan2(b[1] - a[1], b[0] - a[0]),
        El::Arc(a) => (a.start + a.sweep * t + FRAC_PI_2 * a.sweep.signum()).rem_euclid(TAU),
    }
}

struct Found {
    rank: usize,
    far: f64,
    snap: Snap,
}

impl Editor {
    /// En iyi yakalama noktası.
    pub fn snap(&mut self, p: P2, seek: &Seek) -> Option<Snap> {
        self.snaps(p, seek).into_iter().next()
    }
    /// Yakalama adayları: önce türün sırası, sonra uzaklık.
    pub fn snaps(&mut self, p: P2, seek: &Seek) -> Vec<Snap> {
        let max = seek.max;
        let ids = self.near(&[p[0] - max, p[1] - max, p[0] + max, p[1] + max], seek.visible);
        // parça ve nesnesi
        let mut near: Vec<(El, u32)> = vec![];
        let mut found: Vec<Found> = vec![];
        let mut add = |kind, q: P3, dir: Option<f64>, over: bool| {
            let far = dist(p, [q[0], q[1]]);
            if (far <= max || (over && seek.only.is_some())) && seek.wants(kind) {
                found.push(Found { rank: seek.rank(kind), far, snap: Snap { dir, ..Snap::new(kind, q) } });
            }
        };
        let (corners, centers) = (seek.wants(SnapKind::Corner), seek.wants(SnapKind::Centroid));
        let mut closed: Vec<u32> = vec![];
        let mut nodes: Vec<(P2, String)> = vec![];
        for id in ids {
            let e = self.doc.entities.get(id as usize);
            let kind = e.kind();
            if (corners || centers) && matches!(kind, Kind::LwPolyline | Kind::Polyline | Kind::Circle) {
                closed.push(id);
            }
            if let (Kind::Point, Some(name)) = (kind, e.str(0).filter(|s| !s.trim().is_empty())) {
                nodes.push(([e.f()[0], e.f()[1]], name.trim().to_owned()));
            }
            for q in prims::of(&self.doc, id as usize) {
                let (el, ends, z) = match q {
                    Prim::Curve { el, ends, z } => (el, ends, z),
                    Prim::Node { p, insert } => {
                        add(if insert { SnapKind::Insertion } else { SnapKind::Node }, p, None, false);
                        continue;
                    }
                    Prim::Area(_) => continue,
                };
                let t = el.nearest(p);
                let over = dist(p, el.at(t)) <= max;
                if let El::Arc(a) = el {
                    add(SnapKind::Center, [a.c[0], a.c[1], z[0]], None, over);
                }
                if !over {
                    continue;
                }
                let at = |t: f64| {
                    let q = el.at(t);
                    [q[0], q[1], z[0] + (z[1] - z[0]) * t]
                };
                for (end, t) in ends.into_iter().zip([0.0, 1.0]) {
                    if end {
                        // doğrultu, çizginin uzantısına bakar
                        let d = heading(&el, t) + if t == 0.0 { PI } else { 0.0 };
                        add(SnapKind::End, at(t), Some(d.rem_euclid(TAU)), true);
                    }
                }
                if ends == [true; 2] {
                    add(SnapKind::Mid, at(0.5), Some(heading(&el, 0.5)), true);
                }
                if let El::Arc(a) = el {
                    for q in 0..4 {
                        let t = a.param(q as f64 * FRAC_PI_2);
                        if t <= 1.0 {
                            add(SnapKind::Quadrant, at(t), Some(heading(&el, t)), true);
                        }
                    }
                }
                if let Some(o) = seek.from {
                    // önceki noktadan inen dikin ayağı
                    let feet = match el {
                        El::Seg(a, b) => {
                            let d = [b[0] - a[0], b[1] - a[1]];
                            vec![((o[0] - a[0]) * d[0] + (o[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])]
                        }
                        El::Arc(a) => {
                            let u = atan2(o[1] - a.c[1], o[0] - a.c[0]);
                            vec![a.param(u), a.param(u + PI)]
                        }
                    };
                    feet.iter()
                        .filter(|t| (0.0..=1.0).contains(*t))
                        .for_each(|t| add(SnapKind::Perpendicular, at(*t), Some(heading(&el, *t)), true));
                    if let El::Arc(a) = el {
                        for q in tangents(o, a.c, a.r) {
                            let t = a.param_of(q);
                            if t <= 1.0 {
                                add(SnapKind::Tangent, [q[0], q[1], at(t)[2]], Some(heading(&el, t)), true);
                            }
                        }
                    }
                }
                add(SnapKind::Nearest, at(t), Some(heading(&el, t)), true);
                if near.len() < PRIMS {
                    for (o, of) in &near {
                        // aynı çizginin ardışık parçaları köşede zaten buluşur
                        let shared = |q: P2| {
                            *of == id
                                && [0.0, 1.0].iter().any(|s| dist(q, el.at(*s)) < 1e-9)
                                && [0.0, 1.0].iter().any(|s| dist(q, o.at(*s)) < 1e-9)
                        };
                        for (s, t) in el.meets(o) {
                            let on = |t: f64| (-1e-9..=1.0 + 1e-9).contains(&t);
                            if on(s) && on(t) && !shared(el.at(s)) {
                                add(SnapKind::Intersection, at(s), None, false);
                            }
                        }
                    }
                    near.push((el, id));
                }
            }
        }
        if seek.wants(SnapKind::Apparent) {
            self.apparent(p, seek, &mut add);
        }
        let track = |d: &Self, id: u32| ops::to_track(&Entity::of(&d.doc, &d.doc.entities.get(id as usize))).filter(|t| t.closed);
        for t in closed.iter().filter(|_| centers).filter_map(|i| track(self, *i)) {
            if let Some(c) = mass_center(&t) {
                let z = if t.z.iter().all(|z| *z == t.z[0]) { t.z[0] } else { 0.0 };
                add(SnapKind::Centroid, [c[0], c[1], z], None, t.nearest(p).1 <= max);
            }
        }
        for t in closed.iter().filter(|_| corners).filter_map(|i| track(self, *i)).collect::<Vec<_>>() {
            if matches!(t.els[..], [El::Arc(_)]) {
                continue;
            }
            let hits: Vec<usize> = (0..t.els.len()).filter(|i| dist(p, t.els[*i].at(0.0)) <= max).collect();
            // ad yalnız köşesi yakalanan alanda aranır
            let name = if hits.is_empty() { None } else { self.name_in(&t) }.map_or(String::new(), |n| format!("{} ", n.0));
            for i in hits {
                let q = t.els[i].at(0.0);
                let mut snap = Snap::new(SnapKind::Corner, [q[0], q[1], t.z[i]]);
                snap.label = Some(format!("{name}/ {}", i + 1));
                found.push(Found { rank: seek.rank(SnapKind::Corner), far: dist(p, q), snap });
            }
        }
        found.sort_by(|a, b| a.rank.cmp(&b.rank).then(a.far.total_cmp(&b.far)));
        let mut out: Vec<Snap> = vec![];
        for f in found {
            let mut s = f.snap;
            // aynı yer daha belirli bir adla bulunduysa "en yakın" bir şey katmaz
            let again = |o: &Snap| (o.kind == s.kind || s.kind == SnapKind::Nearest) && dist([o.x, o.y], [s.x, s.y]) < 1e-9;
            if out.len() < LIMIT && !out.iter().any(again) {
                if s.kind == SnapKind::Node {
                    let name = nodes.iter().find(|n| n.0 == [s.x, s.y]).map(|n| n.1.clone());
                    s.label = name.or_else(|| self.beside([s.x, s.y]));
                }
                out.push(s);
            }
        }
        out
    }

    /// Uzatılınca imlecin yanında kesişen parçalar.
    fn apparent(&mut self, p: P2, seek: &Seek, add: &mut impl FnMut(SnapKind, P3, Option<f64>, bool)) {
        let w = seek.max * WIDE;
        let mut list: Vec<(El, [f64; 2])> = vec![];
        for id in self.near(&[p[0] - w, p[1] - w, p[0] + w, p[1] + w], seek.visible) {
            for q in prims::of(&self.doc, id as usize) {
                if let Prim::Curve { el, z, .. } = q {
                    if list.len() < PRIMS && dist(p, el.at(el.nearest(p))) <= w {
                        list.push((el, z));
                    }
                }
            }
        }
        let on = |t: f64| (-1e-9..=1.0 + 1e-9).contains(&t);
        for (i, (a, z)) in list.iter().enumerate() {
            for (b, _) in &list[..i] {
                for (s, t) in a.meets(b) {
                    // yay, çemberi boyunca uzar; yeri 1'den büyüktür
                    if on(s) && on(t) {
                        continue;
                    }
                    let q = a.at(s);
                    if hypot(q[0] - p[0], q[1] - p[1]) <= seek.max {
                        let z = if on(s) { z[0] + (z[1] - z[0]) * s } else { 0.0 };
                        add(SnapKind::Apparent, [q[0], q[1], z], None, false);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prims::Arc;

    #[test]
    fn centers_of_mass() {
        // yarım daire: 4r / 3π
        let half = Track {
            els: vec![El::Arc(Arc { c: [5.0, 1.0], r: 3.0, start: 0.0, sweep: PI }), El::Seg([2.0, 1.0], [8.0, 1.0])],
            closed: true,
            z: vec![0.0; 3],
            w: vec![],
        };
        let c = mass_center(&half).unwrap();
        assert!((c[0] - 5.0).abs() < 1e-12 && (c[1] - 1.0 - 4.0 / PI).abs() < 1e-12, "{c:?}");
        let full =
            Track { els: vec![El::Arc(Arc { c: [5.0, 1.0], r: 3.0, start: 0.0, sweep: TAU })], closed: true, z: vec![0.0; 2], w: vec![] };
        let c = mass_center(&full).unwrap();
        assert!((c[0] - 5.0).abs() < 1e-12 && (c[1] - 1.0).abs() < 1e-12, "{c:?}");
    }
}
