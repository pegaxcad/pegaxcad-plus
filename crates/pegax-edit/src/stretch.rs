//! Esnetme ve ortak köşe taşıma.

use crate::cloud::{cloud, ring_of};
use crate::grip::{respline, spline_points};
use crate::index::grown;
use crate::prims::{self, dist, Arc, El, P2, P3};
use crate::request::{insert_vertex, move_vertices, vertex, vertices};
use crate::track::Track;
use crate::{flatten, transform, Editor, Fault};
use pegax_geom::math::tan;
use pegax_geom::Affine;
use pegax_model::{Entity, Kind};
use std::collections::{btree_map::Entry, BTreeMap};

/// Komşu parsellerde aynı sayılan köşeler, m.
pub const SHARED: f64 = 1e-3;

/// `inside`'daki köşeleri `d` kadar taşır; hiçbiri değişmediyse `false`.
pub fn stretch(e: &mut Entity, inside: &dyn Fn(P2) -> bool, d: P2) -> bool {
    if !flatten(e) {
        return false;
    }
    let shift = Affine::translate(d[0], d[1]);
    let moved = |p: P2| if inside(p) { [p[0] + d[0], p[1] + d[1]] } else { p };
    if let Some((size, ring)) = ring_of(e) {
        let new: Vec<P2> = ring.iter().map(|p| moved(*p)).collect();
        return new != ring && cloud(&new, size, e).map(|c| *e = c).is_some();
    }
    match e.kind {
        Kind::Arc => {
            let Some(t) = Track::of(e) else { return false };
            let El::Arc(a) = t.els[0] else { return false };
            let (p, q) = (a.at(0.0), a.at(1.0));
            match (inside(p), inside(q)) {
                (false, false) => false,
                (true, true) => transform(e, &shift),
                _ => {
                    // açıklığı kalır
                    let el = El::Arc(Arc::bulge(moved(p), moved(q), tan(a.sweep / 4.0)));
                    *e = Track { els: vec![el], closed: false, z: vec![e.f[2]; 2], w: vec![] }.entity(e);
                    true
                }
            }
        }
        Kind::Spline => {
            let (v, fit) = spline_points(e);
            let new: Vec<P3> = v.iter().map(|p| [moved([p[0], p[1]])[0], moved([p[0], p[1]])[1], p[2]]).collect();
            new != v && respline(e, &new, fit, e.i[0] & 1 != 0).map(|s| *e = s).is_some()
        }
        Kind::Hatch => {
            let Some(h) = &mut e.hatch else { return false };
            let before = h.loops.clone();
            for l in h.loops.iter_mut().flat_map(|l| l.as_chunks_mut::<2>().0) {
                *l = moved(*l);
            }
            e.outline = None;
            h.loops != before
        }
        Kind::Face3d | Kind::Solid | Kind::Trace => {
            let before = e.f.clone();
            for v in e.f.as_chunks_mut::<3>().0 {
                [v[0], v[1]] = moved([v[0], v[1]]);
            }
            e.f != before
        }
        Kind::Line | Kind::LwPolyline | Kind::Polyline | Kind::Leader => {
            let mut any = false;
            for (k, p) in vertices(e).into_iter().enumerate() {
                if inside([p[0], p[1]]) {
                    any |= vertex(e, k, Some([p[0] + d[0], p[1] + d[1], p[2]]));
                }
            }
            any
        }
        Kind::Ray => inside([e.f[0], e.f[1]]) && transform(e, &shift),
        _ => vertices(e).first().is_some_and(|p| inside([p[0], p[1]])) && transform(e, &shift),
    }
}

fn nearest_vertex(e: &Entity, p: P2) -> bool {
    vertices(e).iter().any(|v| dist([v[0], v[1]], p) <= SHARED)
}

impl Editor {
    /// Köşeyi, onu paylaşan kapalı komşularla birlikte taşır. Köşe komşunun kenarına düşüyorsa ya da komşunun köşesi taşınan
    /// kenarın üzerindeyse önce o kenara köşe eklenir: aralarında boşluk ve bindirme oluşmaz, alanların toplamı değişmez.
    pub(crate) fn share(&mut self, id: u32, from: P2, to: P2) -> Result<Vec<u32>, Fault> {
        let layer = self.doc.entities.get(id as usize).layer();
        let ring = |d: &Self, i: u32| {
            let e = d.doc.entities.get(i as usize);
            let fits = matches!(e.kind(), Kind::LwPolyline | Kind::Polyline) && e.layer() == layer && (!d.locked(i) || i == id);
            fits.then(|| d.entity(i).ok()).flatten().and_then(|mut e| {
                let closed = flatten(&mut e) && ring_of(&e).is_none() && Track::of(&e).is_some_and(|t| t.closed);
                closed.then_some(e)
            })
        };
        let box_of = |p: P2| grown(&[p[0], p[1], p[0], p[1]], SHARED);
        let mut moved: BTreeMap<u32, Entity> = BTreeMap::new();
        for i in self.near(&box_of(from), &[]) {
            let Some(mut e) = ring(self, i) else { continue };
            if nearest_vertex(&e, from) || Track::of(&e).is_some_and(|t| t.nearest(from).1 <= SHARED) && insert_vertex(&mut e, from) {
                moved.insert(i, e);
            }
        }
        if let Entry::Vacant(e) = moved.entry(id) {
            e.insert(self.entity(id)?);
        }
        let ids: Vec<u32> = moved.keys().copied().collect();
        for i in ids {
            let e = &moved[&i];
            let Some(t) = Track::of(e) else { continue };
            let ends = |el: &El| dist(el.at(0.0), from) <= SHARED || dist(el.at(1.0), from) <= SHARED;
            let mut b = prims::EMPTY;
            let own: Vec<El> = t.els.iter().filter(|e| ends(e)).copied().collect();
            own.iter().for_each(|e| e.grow(&mut b));
            let mut add: Vec<P2> = vec![];
            for j in self.near(&grown(&b, SHARED), &[]) {
                let Some(o) = moved.get(&j).cloned().or_else(|| ring(self, j)).filter(|_| j != i) else { continue };
                for v in vertices(&o) {
                    let v = [v[0], v[1]];
                    let on = own.iter().any(|e| dist(e.at(e.nearest(v)), v) <= SHARED);
                    if on && !nearest_vertex(e, v) && !add.iter().any(|a| dist(*a, v) <= SHARED) {
                        add.push(v);
                    }
                }
            }
            if let Some(e) = moved.get_mut(&i) {
                for v in add {
                    if insert_vertex(e, v) {
                        move_vertices(e, v, v, SHARED);
                    }
                }
            }
        }
        let (mut old, mut new) = (vec![], vec![]);
        for (i, mut e) in moved {
            if move_vertices(&mut e, from, to, SHARED) {
                old.push(i);
                new.push(e);
            }
        }
        if old.is_empty() {
            return Err(Fault::Unsupported);
        }
        self.replace(old, &new)
    }
}
