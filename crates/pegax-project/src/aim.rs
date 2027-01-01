//! Çizimin dışından gelen yakalamalar ve seçim: yol ekseninin km'si, yüzeyin kotu, `eksen`'e göre sorgu, çitin dışa aktarılması.

use crate::task::safely;
use crate::{TaskError, Work};
use pegax_edit::prims::El;
use pegax_edit::{Fault, Fence, FenceMode, Height, Query, Request, Seek, Snap, SnapKind, Track};
use pegax_terrain::RoadWorks;
use serde_json::{json, Value};
use std::path::Path;

/// Eksenin sorguda kullanılan kirişlerinin en çok sapması, m.
const SAG: f64 = 1e-3;

/// Yazılan km: 0+420, 12+000.50
pub fn km(v: f64) -> String {
    let r = (v.abs() * 100.0).round() / 100.0;
    let (k, m) = ((r / 1000.0).floor(), r % 1000.0);
    let m = if (m - m.round()).abs() < 1e-9 { format!("{:03}", m.round()) } else { format!("{m:06.2}") };
    format!("{}{k}+{m}", if v < 0.0 { "-" } else { "" })
}

impl Work {
    /// Düzenleyicinin isteği; yolu ya da yüzeyi ilgilendiren kısmı burada tamamlanır.
    pub fn edit(&self, r: Request) -> Result<Value, Fault> {
        safely(|| self.answer(r)).unwrap_or(Err(Fault::Broken))
    }
    fn answer(&self, r: Request) -> Result<Value, Fault> {
        match &r {
            Request::Station { at, side } => return self.station(*at, *side),
            Request::Snaps { .. } => return Ok(self.aimed(r)),
            Request::Ask { text, .. } => self.bind_axis(&[text]),
            Request::Sets { list } => self.bind_axis(&list.iter().map(|l| &l.1).collect::<Vec<_>>()),
            Request::Preview { request } => {
                let t = self.editor().attempt((**request).clone())?;
                let mut v = json!(t);
                v["effects"] = json!(self.terrain().affected(&t.touched));
                return Ok(v);
            }
            _ => {}
        }
        self.editor().guarded(|e| e.call(r)).unwrap_or(Err(Fault::Broken))
    }
    /// `eksen` geçen sorgular için yolun şimdiki ekseni.
    fn bind_axis(&self, list: &[&String]) {
        if !list.iter().any(|q| Query::parse(q).is_ok_and(|q| q.uses_axis())) {
            return;
        }
        let axis = self.terrain().works().map(|w| {
            let a = &w.design().alignment;
            let p: Vec<[f64; 2]> = a.stations(SAG).into_iter().map(|s| a.at(s).p).collect();
            Track { els: p.windows(2).map(|w| El::Seg(w[0], w[1])).collect(), closed: false, z: vec![0.0; p.len()], w: vec![] }
        });
        self.editor().set_axis(axis);
    }
    /// Yazılan km'nin yeri; eşitlikte iki kez geçiyorsa ilki.
    fn station(&self, at: f64, side: f64) -> Result<Value, Fault> {
        let w = self.terrain().works().ok_or(Fault::NoRoad)?;
        let s = w.design().regions().iter().find_map(|r| {
            let s = (at - r.shift) * r.dir;
            (s >= r.from - 1e-6 && s <= r.to + 1e-6).then_some(s)
        });
        let p = w.design().alignment.at(s.ok_or(Fault::OffRoad)?).aside(side);
        Ok(json!([p[0], p[1], self.terrain().heights(&[p])[0]]))
    }
    fn aimed(&self, r: Request) -> Value {
        let Request::Snaps { x, y, max, from, visible, kinds, order, only, surface } = r else { return Value::Null };
        let seek = Seek { max, from, visible: &visible, kinds: &kinds, order: &order, only };
        let mut list = self.editor().snaps([x, y], &seek);
        for s in if seek.only.is_none() { self.snap_references([x, y], &seek) } else { vec![] } {
            // aynı türde yakın olan önce
            let far = |s: &Snap| pegax_geom::math::hypot(s.x - x, s.y - y);
            let k = list.partition_point(|l| (seek.rank(l.kind), far(l)) <= (seek.rank(s.kind), far(&s)));
            list.insert(k, s);
        }
        if seek.wants(SnapKind::Station) {
            if let Some(s) = self.terrain().works().and_then(|w| on_axis(&w, [x, y], max)) {
                let k = list.partition_point(|l| seek.rank(l.kind) <= seek.rank(SnapKind::Station));
                list.insert(k, s);
            }
        }
        let place = seek.wants(SnapKind::Surface);
        if surface || place {
            let at: Vec<[f64; 2]> = list.iter().map(|s| [s.x, s.y]).chain([[x, y]]).collect();
            let z = self.terrain().heights(&at);
            for (s, z) in list.iter_mut().zip(&z).filter(|(s, _)| s.from.is_none()) {
                if let Some(z) = z {
                    (s.z, s.from) = (*z, Some(Height::Surface));
                }
            }
            if let Some(z) = z[z.len() - 1].filter(|_| place) {
                list.push(Snap { from: Some(Height::Surface), ..Snap::new(SnapKind::Surface, [x, y, z]) });
            }
        }
        json!(list)
    }
    /// Çitin aldıklarını ayrı bir dosyaya yazar: biçim uzantıdan. Kırpan kipte parçaları.
    pub fn export_fence(&self, f: &Fence, mode: FenceMode, visible: &[bool], path: &Path) -> Result<usize, TaskError> {
        if self.is_own(path) {
            return Err(TaskError::new("in_place", ""));
        }
        let doc = {
            let mut e = self.editor();
            let taken = e.take(f, mode, visible)?;
            e.fence_document(&taken)
        };
        pegax_io::save(path, &doc).map_err(|e| match e {
            pegax_io::SaveError::Io(e) => TaskError::new("save_io", e),
            pegax_io::SaveError::TooLarge => TaskError::new("too_large", ""),
            pegax_io::SaveError::TooManyLayers(n) => TaskError::new("too_many_layers", n),
        })?;
        Ok(doc.entities.len())
    }
}

/// Eksenin yuvarlak km'si: ekranda birbirinden ayrılabilen en küçük adımın katı.
fn on_axis(w: &RoadWorks, p: [f64; 2], max: f64) -> Option<Snap> {
    let d = w.design();
    let (s, off) = d.alignment.project(p);
    if off.abs() > max {
        return None;
    }
    let step = [1.0, 5.0, 10.0, 20.0, 50.0, 100.0, 500.0, 1000.0].into_iter().find(|v| *v >= 2.0 * max).unwrap_or(1000.0);
    let regions = d.regions();
    let r = regions.iter().find(|r| s <= r.to).or(regions.last())?;
    // adımın katı ya da yolun ucu
    let v = (r.shown(s) / step).round() * step;
    let near = [(v - r.shift) * r.dir, 0.0, d.alignment.length];
    let s = near.into_iter().filter(|q| *q >= 0.0 && *q <= d.alignment.length).min_by(|a, b| (a - s).abs().total_cmp(&(b - s).abs()))?;
    let c = d.alignment.at(s);
    if pegax_geom::math::hypot(c.p[0] - p[0], c.p[1] - p[1]) > max {
        return None;
    }
    let mut snap = Snap::new(SnapKind::Station, [c.p[0], c.p[1], 0.0]);
    snap.dir = Some(pegax_geom::math::atan2(c.u[1], c.u[0]));
    snap.label = Some(km(r.shown(s)));
    Some(snap)
}
