//! Tutamaklar: nesnenin sürüklenebilen yerleri ve sürüklenince olacağı hal.

use crate::cloud::{cloud, ring_of};
use crate::prims::{dist, El, P2, P3};
use crate::request::{circle3, vertex, vertices};
use crate::smooth::spline;
use crate::track::Track;
use crate::{flatten, transform};
use pegax_geom::math::{atan2, hypot, tan, to_degrees};
use pegax_geom::{Affine, Nurbs};
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GripKind {
    Vertex,
    /// kenarın ortası
    Mid,
    Center,
    /// daire ve yayın çeyreği: yarıçap
    Radius,
    /// elipsin eksen ucu
    Axis,
    /// yardımcı çizginin doğrultusu
    Way,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grip {
    pub kind: GripKind,
    pub index: usize,
    pub p: P3,
}

/// Eğrinin sürüklenen noktaları; ikinci değer: eğri onlardan geçiyor.
pub fn spline_points(e: &Entity) -> (Vec<P3>, bool) {
    let (nc, nf, nz) = (e.i[1] as usize, e.i[2] as usize, e.i[3] as usize);
    let fit = nf >= 4;
    let (at, n) = if fit { (nc, nf / 2) } else { (0, nc / 2) };
    // geçiş noktalarının kotları kontrol noktalarınınkinden sonradır
    let z = if fit { nc + nf + nz } else { nc + nf };
    let deep = if fit { e.f.len().saturating_sub(e.i[5] as usize) >= z + n } else { nz == n };
    ((0..n).map(|k| [e.f[at + 2 * k], e.f[at + 2 * k + 1], if deep { e.f[z + k] } else { 0.0 }]).collect(), fit)
}
/// Noktalarından yeniden kurulan eğri.
pub fn respline(like: &Entity, p: &[P3], fit: bool, closed: bool) -> Option<Entity> {
    if fit {
        return Nurbs::through(p, closed).map(|c| spline(&c, p, closed, like));
    }
    // dosyadan gelen düğümler, nokta sayısı aynı kaldıkça korunur
    let old = pegax_model::document::curve(&like.f, &like.i).filter(|c| like.kind == Kind::Spline && c.ctrl.len() == p.len());
    let c = match old {
        Some(mut c) => {
            c.ctrl.iter_mut().zip(p).for_each(|(c, p)| c[..3].copy_from_slice(p));
            c
        }
        None => Nurbs::from_control(p, closed)?,
    };
    Some(spline(&c, &[], closed, like))
}

pub fn grips(e: &Entity) -> Vec<Grip> {
    let mut e = e.clone();
    if !flatten(&mut e) {
        return vec![];
    }
    let f = &e.f;
    let mut out = vec![];
    let mut add = |kind, index, p| out.push(Grip { kind, index, p });
    if let Some((_, ring)) = ring_of(&e) {
        ring.iter().enumerate().for_each(|(k, p)| add(GripKind::Vertex, k, [p[0], p[1], f[0]]));
        return out;
    }
    match e.kind {
        Kind::Line | Kind::LwPolyline | Kind::Polyline => {
            vertices(&e).into_iter().enumerate().for_each(|(k, p)| add(GripKind::Vertex, k, p));
            for (k, el, z) in edges(&e) {
                let m = el.at(0.5);
                add(GripKind::Mid, k, [m[0], m[1], z]);
            }
        }
        Kind::Circle => {
            add(GripKind::Center, 0, [f[0], f[1], f[2]]);
            let d = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)];
            d.iter().enumerate().for_each(|(k, d)| add(GripKind::Radius, k, [f[0] + f[3] * d.0, f[1] + f[3] * d.1, f[2]]));
        }
        Kind::Arc => {
            let Some(t) = Track::of(&e) else { return out };
            let at = |s: f64| t.els[0].at(s);
            add(GripKind::Center, 0, [f[0], f[1], f[2]]);
            [0.0, 1.0].iter().enumerate().for_each(|(k, s)| add(GripKind::Vertex, k, [at(*s)[0], at(*s)[1], f[2]]));
            add(GripKind::Mid, 0, [at(0.5)[0], at(0.5)[1], f[2]]);
        }
        Kind::Ellipse => {
            add(GripKind::Center, 0, [f[0], f[1], f[2]]);
            let (a, b) = ([f[3], f[4]], [-f[6] * f[4], f[6] * f[3]]);
            for (k, d) in [a, b, [-a[0], -a[1]], [-b[0], -b[1]]].iter().enumerate() {
                add(GripKind::Axis, k, [f[0] + d[0], f[1] + d[1], f[2]]);
            }
        }
        Kind::Spline => spline_points(&e).0.into_iter().enumerate().for_each(|(k, p)| add(GripKind::Vertex, k, p)),
        Kind::Ray => {
            add(GripKind::Center, 0, [f[0], f[1], f[2]]);
            // doğrultu tutamağı: ışının üzerinde, tabandan 1 birim
            add(GripKind::Way, 0, [f[0] + f[3], f[1] + f[4], f[2]]);
        }
        _ => vertices(&e).into_iter().enumerate().for_each(|(k, p)| add(GripKind::Vertex, k, p)),
    }
    out
}

/// Köşe sırasıyla kenarlar ve ortalarının kotu.
fn edges(e: &Entity) -> Vec<(usize, El, f64)> {
    let v = vertices(e);
    let closed = e.kind != Kind::Line && e.i[0] & 1 != 0;
    let bulge = |k: usize| match e.kind {
        Kind::LwPolyline => e.f[1 + 3 * k + 2],
        Kind::Polyline => e.f[4 * k + 3],
        _ => 0.0,
    };
    let one = |k: usize| {
        let (a, b) = (v[k], v[(k + 1) % v.len()]);
        let (p, q) = ([a[0], a[1]], [b[0], b[1]]);
        let el = if bulge(k).abs() > 1e-9 && p != q { El::Arc(crate::prims::Arc::bulge(p, q, bulge(k))) } else { El::Seg(p, q) };
        (k, el, (a[2] + b[2]) / 2.0)
    };
    (0..if closed && v.len() > 2 { v.len() } else { v.len().saturating_sub(1) }).map(one).collect()
}

/// `p`'den geçen, uçları `a` ve `b` olan yayın kabarıklığı.
fn bulge_through(a: P2, b: P2, p: P2) -> f64 {
    let (u, v) = ([p[0] - a[0], p[1] - a[1]], [b[0] - p[0], b[1] - p[1]]);
    // çevre açısı: uçtaki iki kirişin dönüşü, yayın yarı açısıdır
    tan(atan2(u[0] * v[1] - u[1] * v[0], u[0] * v[0] + u[1] * v[1]) / 2.0)
}

/// Tutamağı `to`'ya taşır; olmuyorsa `false`.
pub fn drag(e: &mut Entity, kind: GripKind, k: usize, to: P3) -> bool {
    if !flatten(e) {
        return false;
    }
    let p = [to[0], to[1]];
    if let Some((size, mut ring)) = ring_of(e) {
        if k >= ring.len() {
            return false;
        }
        ring[k] = p;
        return cloud(&ring, size, e).map(|c| *e = c).is_some();
    }
    let center = |e: &mut Entity| {
        let t = Affine::translate(p[0] - e.f[0], p[1] - e.f[1]);
        e.f[2] = to[2];
        transform(e, &t)
    };
    match (e.kind, kind) {
        (Kind::Circle | Kind::Arc | Kind::Ellipse | Kind::Ray, GripKind::Center) => center(e),
        (Kind::Circle, GripKind::Radius) => {
            e.f[3] = dist([e.f[0], e.f[1]], p);
            e.f[3] > 1e-9
        }
        (Kind::Ray, GripKind::Way) => {
            let d = [p[0] - e.f[0], p[1] - e.f[1]];
            let l = hypot(d[0], d[1]);
            (e.f[3], e.f[4]) = (d[0] / l, d[1] / l);
            l > 1e-9
        }
        (Kind::Ellipse, GripKind::Axis) => {
            let (f, d) = (&mut e.f, [p[0], p[1]]);
            let d = [d[0] - f[0], d[1] - f[1]];
            let (l, major) = (hypot(d[0], d[1]), hypot(f[3], f[4]));
            if l < 1e-9 {
                return false;
            }
            if k % 2 == 1 {
                f[6] = l / major;
            } else {
                let minor = f[6] * major;
                let s = if k == 0 { 1.0 } else { -1.0 };
                (f[3], f[4], f[6]) = (d[0] * s, d[1] * s, minor / l);
            }
            // büyük eksen hep uzun olandır (DXF: oran en çok 1)
            if f[6] > 1.0 {
                (f[3], f[4]) = (-f[4] * f[6], f[3] * f[6]);
                f[6] = 1.0 / f[6];
                let turn = std::f64::consts::FRAC_PI_2;
                if (f[8] - f[7] - 4.0 * turn).abs() > 1e-9 {
                    (f[7], f[8]) = (f[7] - turn, f[8] - turn);
                }
            }
            true
        }
        (Kind::Arc, _) => {
            let Some(t) = Track::of(e) else { return false };
            let El::Arc(a) = t.els[0] else { return false };
            let (mut s, mut m, mut q) = (a.at(0.0), a.at(0.5), a.at(1.0));
            match (kind, k) {
                (GripKind::Mid, _) => m = p,
                (_, 0) => s = p,
                _ => q = p,
            }
            if kind != GripKind::Mid {
                // ucu taşınan yayın açıklığı kalır
                let el = crate::prims::Arc::bulge(s, q, tan(a.sweep / 4.0));
                m = el.at(0.5);
            }
            let Some((c, r)) = circle3(s, m, q) else { return false };
            let angle = |p: P2| to_degrees(atan2(p[1] - c[1], p[0] - c[0])).rem_euclid(360.0);
            let (x, y) = (angle(s), angle(q));
            let inner = (angle(m) - x).rem_euclid(360.0) < (y - x).rem_euclid(360.0);
            let (x, y) = if inner { (x, y) } else { (y, x) };
            e.f = vec![c[0], c[1], e.f[2], r, x, y];
            true
        }
        (Kind::Spline, _) => {
            let (mut v, fit) = spline_points(e);
            if k >= v.len() {
                return false;
            }
            v[k] = to;
            respline(e, &v, fit, e.i[0] & 1 != 0).map(|s| *e = s).is_some()
        }
        (Kind::Line | Kind::LwPolyline | Kind::Polyline, GripKind::Mid) => {
            let list = edges(e);
            let Some((_, el, _)) = list.get(k) else { return false };
            match el {
                El::Seg(a, b) => {
                    let m = el.at(0.5);
                    let d = [p[0] - m[0], p[1] - m[1]];
                    let v = vertices(e);
                    let j = (k + 1) % v.len();
                    let ends = [(k, *a, v[k][2]), (j, *b, v[j][2])];
                    ends.into_iter().all(|(k, q, z)| vertex(e, k, Some([q[0] + d[0], q[1] + d[1], z])))
                }
                El::Arc(_) => {
                    let b = bulge_through(el.at(0.0), el.at(1.0), p);
                    e.f[if e.kind == Kind::LwPolyline { 1 + 3 * k + 2 } else { 4 * k + 3 }] = b;
                    b.is_finite() && b.abs() < 1e6
                }
            }
        }
        _ => vertex(e, k, Some(to)),
    }
}

/// Eğriye nokta ekler ya da (`at` yoksa) `k`'yıncıyı siler.
pub fn spline_edit(e: &mut Entity, k: usize, at: Option<P2>) -> bool {
    let (mut v, fit) = spline_points(e);
    let closed = e.i[0] & 1 != 0;
    match at {
        None => {
            if k >= v.len() || v.len() <= if closed { 3 } else { 2 } {
                return false;
            }
            v.remove(k);
        }
        Some(p) => {
            // eğrinin üzerindeki yer, iki yanındaki noktaların arasına girer
            let Some(s) = crate::Smooth::of(e) else { return false };
            let u = s.nearest(p).0;
            let near: Vec<f64> = v.iter().map(|q| s.nearest([q[0], q[1]]).0).collect();
            let q = s.derivatives(u).0;
            let j = near.iter().position(|n| *n > u).unwrap_or(if closed { v.len() } else { v.len() - 1 }).max(1);
            v.insert(j, q);
        }
    }
    respline(e, &v, fit, closed).map(|s| *e = s).is_some()
}
