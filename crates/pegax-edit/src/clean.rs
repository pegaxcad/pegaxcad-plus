//! Çizim temizliği: sıfır uzunluk, çift nesne, üst üste binen çizgi, ardışık çift köşe. Önce rapor, sonra onayla uygulama.

use crate::index::{grown, parallel};
use crate::ops::to_track;
use crate::prims::{dist, El, P2};
use crate::track::Track;
use crate::{Editor, Fault};
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Flaw {
    Zero,
    Twin,
    Overlap,
    Vertex,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Audit {
    /// boyu toleranstan kısa olanlar
    pub zero: Vec<u32>,
    /// kalan, silinecek
    pub twins: Vec<(u32, u32)>,
    /// tek çizgi olacak kümeler
    pub overlaps: Vec<Vec<u32>>,
    /// ardışık çift köşesi olanlar ve fazla köşe sayısı
    pub vertices: Vec<(u32, usize)>,
}

/// Ardışık çift köşeleri siler; sayılarını verir.
pub fn dedupe(e: &mut Entity, tol: f64) -> usize {
    let v = crate::request::vertices(e);
    let closed = e.i.first().is_some_and(|i| i & 1 != 0);
    let twin = |a: usize, b: usize| dist([v[a][0], v[a][1]], [v[b][0], v[b][1]]) <= tol;
    let mut drop = vec![];
    let mut last = 0;
    for k in 1..v.len() {
        if twin(last, k) {
            drop.push(k);
        } else {
            last = k;
        }
    }
    if closed && last > 0 && twin(last, 0) {
        drop.push(last);
        drop.sort_unstable();
    }
    let mut n = 0;
    for k in drop.into_iter().rev() {
        // silinen köşeden çıkan kenarın yayı ve genişliği, yerine geçen önceki köşenindir
        let carry = match e.kind {
            Kind::LwPolyline if k > 0 => Some((1 + 3 * k + 2, 1 + 3 * (k - 1) + 2)),
            Kind::Polyline if k > 0 => Some((4 * k + 3, 4 * (k - 1) + 3)),
            _ => None,
        };
        if let Some((a, b)) = carry {
            e.f[b] = e.f[a];
        }
        if let Some(w) = e.widths.as_mut().filter(|w| k > 0 && w.len() >= 2 * k + 2) {
            (w[2 * k - 2], w[2 * k - 1]) = (w[2 * k], w[2 * k + 1]);
        }
        n += crate::request::vertex(e, k, None) as usize;
    }
    n
}

fn same(a: &Track, b: &Track, tol: f64) -> bool {
    let near = |p: P2, q: P2| dist(p, q) <= tol;
    let level = |a: &Track, b: &Track| a.z.iter().zip(&b.z).all(|(p, q)| (p - q).abs() <= tol);
    let n = a.els.len();
    if n != b.els.len() || a.closed != b.closed {
        return false;
    }
    let from = |b: &Track| {
        // kapalıda başlangıç köşesi ayrı olabilir
        (0..if a.closed { n } else { 1 }).any(|s| {
            near(a.els[0].at(0.0), b.els[s].at(0.0))
                && (0..n).all(|k| {
                    let (x, y) = (&a.els[k], &b.els[(k + s) % n]);
                    near(x.at(0.0), y.at(0.0)) && near(x.at(0.5), y.at(0.5)) && near(x.at(1.0), y.at(1.0))
                })
                && (s > 0 || level(a, b))
        })
    };
    if let (El::Arc(x), El::Arc(y), true) = (&a.els[0], &b.els[0], a.closed && n == 1) {
        return near(x.c, y.c) && (x.r - y.r).abs() <= tol && level(a, b);
    }
    from(b) || from(&b.reversed())
}

impl Editor {
    /// `ids` boşsa görünen bütün nesneler. Çift ve üst üste sayılmak için katman aynı olmalıdır.
    pub fn audit(&mut self, ids: &[u32], visible: &[bool], tol: f64) -> Result<Audit, Fault> {
        crate::finite(&[tol])?;
        if tol < 0.0 {
            return Err(Fault::Invalid);
        }
        self.prepare();
        let mut ids = if ids.is_empty() { self.on_layers(visible) } else { self.group(ids) };
        let kinds = [Kind::Line, Kind::LwPolyline, Kind::Polyline, Kind::Circle, Kind::Arc];
        ids.retain(|i| self.alive(*i) && !self.locked(*i) && kinds.contains(&self.doc.entities.get(*i as usize).kind()));
        let set: BTreeSet<u32> = ids.iter().copied().collect();
        let this = &*self;
        let layer = |i: u32| this.doc.entities.get(i as usize).layer();
        let tracks: Vec<(Option<Track>, usize)> = parallel(ids.len(), |k| {
            let Ok(mut e) = this.entity(ids[k]) else { return (None, 0) };
            let t = to_track(&e);
            (t, if matches!(e.kind, Kind::LwPolyline | Kind::Polyline) { dedupe(&mut e, tol) } else { 0 })
        });
        let of: BTreeMap<u32, &Track> = ids.iter().zip(&tracks).filter_map(|(i, t)| Some((*i, t.0.as_ref()?))).collect();
        let mut out = Audit::default();
        for (i, (t, extra)) in ids.iter().zip(&tracks) {
            if t.as_ref().is_none_or(|t| t.length() <= tol) {
                out.zero.push(*i);
            } else if *extra > 0 {
                out.vertices.push((*i, *extra));
            }
        }
        let zero: BTreeSet<u32> = out.zero.iter().copied().collect();
        let line = |t: &Track| if let ([El::Seg(a, b)], false) = (&t.els[..], t.closed) { Some((*a, *b)) } else { None };
        // aynı doğrultuda, birbirine binen çizgiler
        let laid = |s: &Track, t: &Track| {
            let (Some((a, b)), Some((c, d))) = (line(s), line(t)) else { return false };
            let l = dist(a, b);
            let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let along = |p: P2| (p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1];
            let off = |p: P2| ((p[0] - a[0]) * u[1] - (p[1] - a[1]) * u[0]).abs();
            let (x, y) = (along(c).min(along(d)), along(c).max(along(d)));
            let flat = s.z.iter().chain(&t.z).all(|z| (z - s.z[0]).abs() <= tol);
            off(c) <= tol && off(d) <= tol && x.max(0.0) < y.min(l) - tol && flat
        };
        let hits: Vec<(Vec<u32>, Vec<u32>)> = parallel(ids.len(), |k| {
            let i = ids[k];
            let Some(t) = of.get(&i).filter(|_| !zero.contains(&i)) else { return Default::default() };
            let near = this.index.query(&grown(this.index.get(i), tol));
            let near = near.into_iter().filter(|j| *j > i && set.contains(j) && !zero.contains(j) && layer(*j) == layer(i));
            let (mut twins, mut laps) = (vec![], vec![]);
            for j in near {
                let Some(o) = of.get(&j) else { continue };
                if same(t, o, tol) {
                    twins.push(j);
                } else if laid(t, o) {
                    laps.push(j);
                }
            }
            (twins, laps)
        });
        let mut gone = BTreeSet::new();
        for (i, (twins, _)) in ids.iter().zip(&hits) {
            if !gone.contains(i) {
                out.twins.extend(twins.iter().filter(|j| gone.insert(**j)).map(|j| (*i, *j)));
            }
        }
        // binenler zincirleme tek küme
        let mut root: BTreeMap<u32, u32> = BTreeMap::new();
        fn find(root: &BTreeMap<u32, u32>, mut i: u32) -> u32 {
            while let Some(p) = root.get(&i).filter(|p| **p != i) {
                i = *p;
            }
            i
        }
        for (i, (_, laps)) in ids.iter().zip(&hits).filter(|h| !gone.contains(h.0)) {
            for j in laps.iter().filter(|j| !gone.contains(j)) {
                let (a, b) = (find(&root, *i), find(&root, *j));
                root.insert(a, a.min(b));
                root.insert(b, a.min(b));
            }
        }
        let mut sets: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        root.keys().for_each(|i| sets.entry(find(&root, *i)).or_default().push(*i));
        out.overlaps = sets.into_values().collect();
        Ok(out)
    }
    /// Raporun seçilen bölümlerini tek adımda uygular.
    pub(crate) fn clean(&mut self, a: &Audit, what: &[Flaw], tol: f64) -> Result<Vec<u32>, Fault> {
        let on = |f| what.contains(&f);
        let (mut old, mut new): (Vec<u32>, Vec<Entity>) = (vec![], vec![]);
        if on(Flaw::Overlap) {
            for set in &a.overlaps {
                let first = self.entity(set[0])?;
                let o = [first.f[0], first.f[1]];
                let (dx, dy) = (first.f[3] - o[0], first.f[4] - o[1]);
                let along = |p: &P2| (p[0] - o[0]) * dx + (p[1] - o[1]) * dy;
                let mut ends = vec![];
                for i in set {
                    let e = self.entity(*i)?;
                    ends.extend([[e.f[0], e.f[1]], [e.f[3], e.f[4]]]);
                }
                ends.sort_by(|a, b| along(a).total_cmp(&along(b)));
                let (p, q) = (ends[0], ends[ends.len() - 1]);
                old.insert(new.len(), set[0]);
                new.push(first.like(Kind::Line, vec![p[0], p[1], first.f[2], q[0], q[1], first.f[2]], vec![]));
                old.extend(&set[1..]);
            }
        }
        if on(Flaw::Vertex) {
            let gone: BTreeSet<u32> = if on(Flaw::Twin) { a.twins.iter().map(|t| t.1).collect() } else { BTreeSet::new() };
            for (i, _) in a.vertices.iter().filter(|v| !gone.contains(&v.0)) {
                let mut e = self.entity(*i)?;
                if dedupe(&mut e, tol) > 0 {
                    old.insert(new.len(), *i);
                    new.push(e);
                }
            }
        }
        if on(Flaw::Zero) {
            old.extend(&a.zero);
        }
        if on(Flaw::Twin) {
            old.extend(a.twins.iter().map(|t| t.1));
        }
        self.replace(old, &new)
    }
}
