//! Başka bir çizimi açık çizime katma ve başka koordinat sistemine geçirme.

use crate::link::Bind;
use crate::prims::P2;
use crate::{explode, flatten, transform, Editor, Fault, Flow};
use pegax_geom::math::{atan2, cos, hypot, sin};
use pegax_geom::Affine;
use pegax_model::{Document, Entity, Kind};
use std::collections::HashMap;

/// Nesneyi `f`'in (projeksiyon değişimi) yerine geçirir. Köşeler tek tek dönüşür; daire, yay, yazı ve blok, yerindeki
/// ölçek ve dönüklükle bütün olarak taşınır. Taşınamayan (eğik düzlemde) ya da sistemin dışına düşen için `false`.
pub fn reproject(e: &mut Entity, f: &dyn Fn(P2) -> P2) -> bool {
    /// yerel türevin adımı, m
    const D: f64 = 1.0;
    let before = e.clone();
    let around = |p: P2| {
        let q = f(p);
        let (a, b) = (f([p[0] - D, p[1]]), f([p[0] + D, p[1]]));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let (k, th) = (hypot(dx, dy) / (2.0 * D), atan2(dy, dx));
        let (c, s) = (k * cos(th), k * sin(th));
        Affine { a: c, b: s, c: -s, d: c, e: q[0] - c * p[0] + s * p[1], f: q[1] - s * p[0] - c * p[1] }
    };
    let move_to = |v: &mut [f64]| {
        if !v[0].is_nan() {
            [v[0], v[1]] = f([v[0], v[1]]);
        }
    };
    let done = flatten(e)
        && match e.kind {
            Kind::Line | Kind::Face3d | Kind::Solid | Kind::Trace | Kind::Point => {
                e.f.as_chunks_mut::<3>().0.iter_mut().for_each(|v| move_to(v));
                true
            }
            Kind::LwPolyline if e.outline.is_none() => {
                e.f[1..].as_chunks_mut::<3>().0.iter_mut().for_each(|v| move_to(v));
                true
            }
            Kind::Polyline => {
                let mesh = e.i[0] & 64 != 0;
                let own = |flags: &i32| !mesh || flags & 64 != 0;
                e.f.as_chunks_mut::<4>().0.iter_mut().zip(&e.i[3..]).filter(|(_, b)| own(b)).for_each(|(v, _)| move_to(v));
                true
            }
            Kind::Leader => {
                e.f.as_chunks_mut::<2>().0.iter_mut().for_each(|v| move_to(v));
                true
            }
            Kind::Hatch => match (&mut e.hatch, &mut e.outline) {
                (Some(h), None) => {
                    if let Some(p) = h.loops.iter().find(|l| l.len() >= 2).map(|l| [l[0], l[1]]) {
                        // çizgi deseni yerel dönüklükle, sınır köşe köşe
                        let loops = std::mem::take(&mut h.loops);
                        let done = transform(e, &around(p));
                        if let Some(h) = &mut e.hatch {
                            h.loops = loops;
                            h.loops.iter_mut().for_each(|l| l.as_chunks_mut::<2>().0.iter_mut().for_each(|v| move_to(v)));
                        }
                        done
                    } else {
                        true
                    }
                }
                _ => e.f.len() >= 2 && transform(e, &around([e.f[0], e.f[1]])),
            },
            Kind::Dimension | Kind::Other => false,
            Kind::LwPolyline => transform(e, &around([e.f[1], e.f[2]])),
            _ => e.f.len() >= 2 && transform(e, &around([e.f[0], e.f[1]])),
        };
    let good = done && !e.f.iter().any(|v| v.is_infinite()) && (e.kind == Kind::Hatch || e.f.len() < 2 || !e.f[0].is_nan());
    if !good {
        *e = before;
    }
    good
}

impl Editor {
    /// Çizimin model alanını tek adımda katar. `change` her nesneye uygulanır, `false` dediği alınmaz. Aynı adlı ama içeriği
    /// ayrı blok `önek$ad` olur. Eklenenlerin kimlikleri ve alınamayanların sayısı.
    pub fn bring(&mut self, from: Document, prefix: &str, change: &dyn Fn(&mut Entity) -> bool) -> Result<(Vec<u32>, usize), Fault> {
        self.bring_as(from, prefix, change, None)
    }
    /// [`Editor::bring`]; `layer` verilirse katmanlar onun döndürdüğü adla gelir.
    pub fn bring_as(
        &mut self,
        from: Document,
        prefix: &str,
        change: &dyn Fn(&mut Entity) -> bool,
        layer: Option<&dyn Fn(&str) -> String>,
    ) -> Result<(Vec<u32>, usize), Fault> {
        let from = Editor::new(from).0;
        let moved = |e: &mut Entity| {
            if let Some(f) = layer {
                e.layer = Some(f(e.layer.as_deref().unwrap_or("0")));
            }
        };
        let mut names: HashMap<String, String> = HashMap::new();
        let mut defs = vec![];
        for b in from.doc.blocks().iter().filter(|b| !b.gone) {
            let Some(d) = from.block_def(&b.name) else { continue };
            let have = self.doc.block(&d.name).is_some_and(|b| !b.gone);
            if have && layer.is_none() && self.block_def(&d.name).is_some_and(|x| x == d) {
                continue;
            }
            if have {
                let stem = format!("{}${}", prefix.to_uppercase(), d.name.trim_start_matches('*'));
                let free = (0..).map(|k| if k == 0 { stem.clone() } else { format!("{stem}_{k}") });
                let name = free.into_iter().find(|n| self.doc.block(n).is_none()).unwrap_or(stem);
                names.insert(d.name.clone(), name);
            }
            defs.push(d);
        }
        let rename = |e: &mut Entity| {
            if matches!(e.kind, Kind::Insert | Kind::Dimension) {
                if let Some(Some(n)) = e.s.first_mut() {
                    if let Some(new) = names.get(&n.to_uppercase()) {
                        *n = new.clone();
                    }
                }
            }
        };
        for d in &mut defs {
            if let Some(n) = names.get(&d.name) {
                d.name = n.clone();
            }
            d.entities.iter_mut().for_each(rename);
            // bloğun "0" katmanındaki içeriği yerleşimin katmanını alır: öyle kalır
            d.entities.iter_mut().filter(|e| e.layer.as_deref().is_some_and(|l| l != "0")).for_each(moved);
        }
        let mut lost = 0;
        let mut list = vec![];
        for i in from.on_layers(&[]) {
            let mut e = from.entity(i)?;
            // ölçünün yazısı ve okları bloğundadır: yerleşime çevrilmeden taşınmaz
            if e.kind == Kind::Dimension {
                let Some(x) = crate::ops::dimension_as_insert(&from.doc, &e) else {
                    lost += 1;
                    continue;
                };
                e = x;
            }
            rename(&mut e);
            if change(&mut e) {
                moved(&mut e);
                list.push(e);
            } else {
                lost += 1;
            }
        }
        // kullanılan biçemler: çizimde yoksa gelir
        for s in &from.doc.styles {
            if self.doc.styles.iter().all(|x| !x.name.eq_ignore_ascii_case(&s.name)) {
                self.doc.styles.push(s.clone());
                self.tables.texts.push(s.clone());
            }
        }
        for l in from.doc.line_types() {
            if self.doc.line_type_id(&l.name.to_uppercase()).is_none() {
                self.doc.set_line_type(l.clone());
                let new = from.doc.line_type_records.iter().filter(|r| r.name.eq_ignore_ascii_case(&l.name));
                self.doc.line_type_records.extend(new.cloned());
            }
        }
        let names: Vec<String> = from.doc.layers.iter().map(|l| layer.map_or_else(|| l.name.clone(), |f| f(&l.name))).collect();
        let layers: Vec<(&str, u32)> = names.iter().zip(&from.doc.layers).map(|(n, l)| (&n[..], l.color as u32)).collect();
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], list);
        f.defs = defs;
        Ok((self.commit_flow(vec![], f, &layers, Bind::Break)?, lost))
    }
    /// Verilen nesneler, kaydedilebilir ayrı bir çizim olarak.
    pub fn document_of(&mut self, ids: &[u32]) -> Document {
        let mut d = self.shell();
        for i in ids {
            if let Ok(e) = self.entity(*i) {
                d.push(&e);
            }
        }
        d
    }
}

/// Bloğu ve ölçüyü en çok `depth` düzey açarak nesnenin parçaları; açılamayan verilmez, sayılır.
pub fn flat_parts(doc: &Document, e: Entity, depth: usize, out: &mut Vec<Entity>) -> usize {
    if !matches!(e.kind, Kind::Insert | Kind::Dimension) {
        out.push(e);
        return 0;
    }
    match explode(doc, &e) {
        Ok(list) if depth > 0 => list.into_iter().map(|x| flat_parts(doc, x, depth - 1, out)).sum(),
        _ => 1,
    }
}
