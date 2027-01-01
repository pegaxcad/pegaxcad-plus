//! Adlı yüzeylerin çizimle bağı: sınır ve kırık hattı çizimden alma, kırık hat kotu, denetim ve düzeltme önizlemesi, kontrol
//! ölçüsü, su yolu, eğrilerin ve lejantın çizime işlenmesi, sade üçgen model. Yüzeyin kendisi arazi çalışmasındadır
//! ([`pegax_terrain::surfaces`]).

use crate::points::{line, row};
use crate::task::{value, TaskError};
use crate::Work;
use pegax_geom::math::hypot;
use pegax_model::{Document, Entity, Kind};
use pegax_terrain::{suggested_edge, Band, Groups, Input, Members, Objects, Repair, Report, Settings};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;

type P2 = [f64; 2];
type P3 = [f64; 3];

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// Seçilen nesnelerden kurulacak yüzey: kaç nokta, çizgi ve 3B yüz alınır, ne alınmaz, sonucu ne olur. Hiçbir şey değişmez.
    /// `edge`: dış kenar sınırı (yoksa öneri); `draw`: en çok bu kadar kenar çizilsin diye döner
    Take {
        ids: Vec<u32>,
        #[serde(default)]
        zero: Option<bool>,
        #[serde(default)]
        edge: Option<f64>,
        #[serde(default)]
        draw: usize,
        #[serde(default)]
        visible: Vec<bool>,
    },
    /// Gizli grubun üyeleri (yüzeyin seçilmiş nesneleri) ya da `group` yoksa katmandaki, yüzeye girebilen nesneler
    Members {
        #[serde(default)]
        group: Option<String>,
        #[serde(default)]
        layer: Option<i32>,
        /// kotlu çizgiler de (eşyükselti katmanı)
        #[serde(default)]
        lines: bool,
    },
    /// Yüzeyin sınır halkaları
    Outline { id: Option<u32> },
    /// Bütün sorunlar; şüpheli kotlar en şüpheliden
    Problems { id: Option<u32>, angle: f64 },
    /// Otomatik düzeltmeyi dener, değiştirmez
    Propose { id: Option<u32>, repair: Repair },
    /// Yüzeyin, seçilen kontrol noktalarıyla farkı
    Compare { id: Option<u32>, points: Vec<u32> },
    /// Su yolu; `layer` verilirse 3B çizgi olarak çizime
    Water {
        id: Option<u32>,
        x: f64,
        y: f64,
        #[serde(default)]
        layer: Option<String>,
    },
    /// Kapalı çizgilerin halkaları (sınır, delik)
    Rings { ids: Vec<u32> },
    /// Çizgilerin kotlu köşeleri (kırık hat); kotsuz köşe yüzeyden, yoksa komşularından
    Lines { ids: Vec<u32>, id: Option<u32> },
    /// Çizgilerin köşe kotlarını iki uç arasında eğimle doldurur; uç kotu verilmezse çizgidekidir
    Grade {
        ids: Vec<u32>,
        #[serde(default)]
        from: Option<f64>,
        #[serde(default)]
        to: Option<f64>,
    },
    /// Seçili zeminin eğrileri ve kot yazıları çizime
    Contours,
    /// Kot boyamasının lejantı çizime; `at` sol üst köşe, `row` satır yüksekliği (m)
    Legend { at: P2, row: f64, title: String },
    /// Sade üçgen model: ayrı dosyaya ya da `path` yoksa çizime
    Simplify {
        id: Option<u32>,
        most: f64,
        #[serde(default)]
        path: Option<PathBuf>,
        #[serde(default)]
        layer: String,
        /// yalnız sayıları ver
        #[serde(default)]
        dry: bool,
    },
}

/// Yüzeye verilen nesnelerden alınanlar.
#[derive(Default)]
struct Taken {
    members: Members,
    /// kotsuz nokta ve çizgi sayısı
    flat: usize,
    /// yüzeye giremeyen türdekiler
    unfit: usize,
    /// kotu tam 0 olan noktalar
    zeros: Vec<u32>,
}
fn spot(x: f64, y: f64) -> [i64; 2] {
    [(x * 1000.0).round() as i64, (y * 1000.0).round() as i64]
}
fn taken(doc: &Document, ids: &[u32]) -> Taken {
    let mut out = Taken::default();
    for i in ids.iter().filter(|i| (**i as usize) < doc.entities.len()) {
        let r = doc.entities.get(*i as usize);
        if r.is_hidden() || r.is_deleted() {
            continue;
        }
        let f = r.f();
        match r.kind() {
            Kind::Point if f[2].is_nan() => out.flat += 1,
            Kind::Point => {
                if f[2] == 0.0 {
                    out.zeros.push(*i);
                }
                // katmandan kurulan yüzeyle aynı kot: çizimde kot f32'nin en kısa ondalığıdır (`Base::new`)
                let z = f[2] as f32;
                out.members.points.push([f[0], f[1], z.to_string().parse().unwrap_or(f[2])]);
            }
            Kind::Face3d => {
                let w = |k: usize| [f[3 * k], f[3 * k + 1], f[3 * k + 2]];
                out.members.faces.push([w(0), w(1), w(2)]);
                if (f[9] - f[6]).abs() > 1e-9 || (f[10] - f[7]).abs() > 1e-9 {
                    out.members.faces.push([w(0), w(2), w(3)]);
                }
            }
            _ => match line(&r) {
                Some((_, v)) if v.len() > 1 && v.iter().all(|p| !p[2].is_nan()) => out.members.lines.push(v),
                Some(_) => out.flat += 1,
                None => out.unfit += 1,
            },
        }
    }
    out
}

/// Kotları iki uçtan yol boyuyla orantılı doldurur.
pub(crate) fn graded(p: &[P3], from: f64, to: f64) -> Vec<P3> {
    let mut along = vec![0.0];
    p.windows(2).for_each(|w| along.push(along[along.len() - 1] + hypot(w[1][0] - w[0][0], w[1][1] - w[0][1])));
    let all = along[along.len() - 1];
    p.iter().zip(&along).map(|(p, s)| [p[0], p[1], if all > 0.0 { from + (to - from) * s / all } else { from }]).collect()
}
/// Bilinmeyen kotları (NaN) iki yanındaki bilinenlerden doldurur; hiçbiri bilinmiyorsa `None`.
fn filled(p: &[P3]) -> Option<Vec<P3>> {
    let known: Vec<usize> = (0..p.len()).filter(|i| !p[*i][2].is_nan()).collect();
    let (first, last) = (*known.first()?, *known.last()?);
    let mut out = p.to_vec();
    (0..first).for_each(|i| out[i][2] = p[first][2]);
    (last..p.len()).for_each(|i| out[i][2] = p[last][2]);
    for w in known.windows(2) {
        let part = graded(&p[w[0]..=w[1]], p[w[0]][2], p[w[1]][2]);
        out[w[0]..=w[1]].copy_from_slice(&part);
    }
    Some(out)
}
pub(crate) fn polyline(p: &[P3], closed: bool) -> Entity {
    let f = p.iter().flat_map(|p| [p[0], p[1], p[2], 0.0]).collect();
    // 3B çoklu çizgi ve köşeleri
    Entity::new(Kind::Polyline, f, [8 | closed as i32, 0, 0].into_iter().chain(p.iter().map(|_| 32)).collect())
}

impl Work {
    /// Arazi hesabı; kullanılan nokta gruplarının üyeleri önce çizimden alınır.
    pub fn update_terrain(&self, s: &Settings) -> Report {
        self.gather(s);
        self.current_terrain().update(s)
    }
    /// [`update_terrain`](Self::update_terrain); bu sırada yenisi istenirse `None`.
    pub fn update_terrain_latest(&self, s: &Settings) -> Option<Report> {
        self.gather(s);
        self.current_terrain().update_latest(s)
    }
    fn gather(&self, s: &Settings) {
        let names =
            s.surfaces.iter().flat_map(|n| &n.inputs).filter_map(|i| if let Input::Group { name } = i { Some(name.clone()) } else { None });
        let mut e = self.editor();
        let mut groups = Groups::new();
        for n in names {
            let ids = e.groups().into_iter().find(|g| g.name == n).map(|g| g.ids).unwrap_or_else(|| e.members(&n));
            let t = &e.doc().entities;
            let list = ids.iter().map(|i| t.get(*i as usize)).filter(|r| r.kind() == Kind::Point && !r.is_hidden());
            let level = |r: pegax_model::EntRef| Some([r.f()[0], r.f()[1], r.f()[2]]).filter(|p| !p[2].is_nan() && p[2] != 0.0);
            let points = list.filter_map(level).collect();
            groups.insert(n, points);
        }
        let mut objects = Objects::new();
        for n in s.surfaces.iter().flat_map(|n| &n.inputs) {
            if let Input::Objects { group, .. } = n {
                let ids = e.groups().into_iter().find(|g| g.name == *group).map_or(vec![], |g| g.ids);
                objects.insert(group.clone(), taken(e.doc(), &ids).members);
            }
        }
        drop(e);
        let t = self.terrain();
        t.set_groups(groups);
        t.set_objects(objects);
    }

    pub(crate) fn surfaces(&self, job: Job) -> Result<Value, TaskError> {
        let none = || TaskError::new("site_ground", "");
        let t = self.current_terrain();
        match job {
            Job::Members { group: None, layer, lines } => {
                let e = self.editor();
                let doc = e.doc();
                let own = |i: &usize| {
                    let r = doc.entities.get(*i);
                    let level = || line(&r).is_some_and(|(_, v)| v.len() > 1 && v.iter().all(|p| !p[2].is_nan()));
                    let fits = if matches!(r.kind(), Kind::Point | Kind::Face3d) { !r.f()[2].is_nan() } else { lines && level() };
                    fits && !r.is_hidden()
                        && !r.is_deleted()
                        && !r.is_paper()
                        && layer.is_none_or(|l| doc.layers.get(l as usize).is_some_and(|l| Some(&l.name[..]) == doc.name(r.layer())))
                };
                value((0..doc.entities.len()).filter(own).collect::<Vec<_>>())
            }
            Job::Members { group: Some(group), .. } => {
                value(self.editor().groups().into_iter().find(|g| g.name == group).map_or(vec![], |g| g.ids))
            }
            Job::Take { ids, zero, edge, draw, visible } => {
                let e = self.editor();
                let taken = taken(e.doc(), &ids);
                let m = &taken.members;
                let zeros = m.points.iter().filter(|p| p[2] == 0.0).count();
                // ötekilerin kotu 0'dan belirgin uzaksa 0,000 büyük olasılıkla girilmemiş kottur
                let mut z: Vec<f64> = m.points.iter().chain(m.lines.iter().flatten()).map(|p| p[2]).filter(|z| *z != 0.0).collect();
                z.sort_unstable_by(f64::total_cmp);
                let doubtful = zeros > 0
                    && z.get(z.len() / 2).is_some_and(|mid| {
                        let spread = z[z.len() * 9 / 10] - z[z.len() / 10];
                        mid.abs() > 5.0_f64.max(3.0 * spread)
                    });
                let zero = zero.unwrap_or(!doubtful);
                let plain = m.build(zero, 0.0);
                let suggested = plain.as_ref().map_or(0.0, |p| suggested_edge(&p.0));
                let edge = edge.unwrap_or(suggested);
                let built = if edge > 0.0 { m.build(zero, edge) } else { plain };
                let (mut lines, mut lonely, mut left) = (vec![], 0, vec![]);
                if let Some((t, _)) = &built {
                    let used: std::collections::HashSet<[i64; 2]> =
                        (0..t.m.x.len()).map(|i| spot(t.m.x[i] + t.m.origin[0], t.m.y[i] + t.m.origin[1])).collect();
                    let points = m.points.iter().filter(|p| zero || p[2] != 0.0);
                    lonely = points.filter(|p| !used.contains(&spot(p[0], p[1]))).count();
                    let at = |i: u32| [t.m.x[i as usize] + t.m.origin[0], t.m.y[i as usize] + t.m.origin[1]];
                    let edges = t.m.edges();
                    if edges.len() <= draw {
                        lines = edges.iter().map(|e| [at(e[0]), at(e[1])]).collect();
                    }
                    // seçilenlerin yüzeyi içinde kalıp alınmamış kotlu noktalar
                    let had: std::collections::HashSet<u32> = ids.iter().copied().collect();
                    let doc = e.doc();
                    let name = |i: usize| doc.layers.iter().position(|l| Some(&l.name[..]) == doc.name(doc.entities.get(i).layer()));
                    left = (0..doc.entities.len())
                        .filter(|i| !had.contains(&(*i as u32)))
                        .filter(|i| {
                            let r = doc.entities.get(*i);
                            r.kind() == Kind::Point && !r.is_hidden() && !r.is_paper() && !r.f()[2].is_nan() && r.f()[2] != 0.0 && {
                                let p = r.f();
                                t.triangle_at(p[0], p[1]).is_some()
                            }
                        })
                        .filter(|i| visible.is_empty() || name(*i).is_none_or(|l| visible.get(l).copied().unwrap_or(true)))
                        .map(|i| i as u32)
                        .collect();
                }
                Ok(json!({
                    "points": m.points.len() - if zero { 0 } else { zeros }, "lines": m.lines.len(), "faces": m.faces.len(), "flat": taken.flat, "unfit": taken.unfit,
                    "zeros": zeros, "zeroIds": taken.zeros, "doubtful": doubtful, "zero": zero, "suggested": suggested, "edge": edge,
                    "vertices": built.as_ref().map_or(0, |b| b.0.m.x.len()), "triangles": built.as_ref().map_or(0, |b| b.0.m.triangle_count()),
                    "removed": built.as_ref().map_or(0, |b| b.1), "lonely": lonely, "left": left, "edges": lines,
                }))
            }
            Job::Outline { id } => value(t.outlines(id).ok_or_else(none)?),
            Job::Problems { id, angle } => value(t.problems(id, angle.clamp(0.1, 30.0), 200).ok_or_else(none)?),
            Job::Propose { id, repair } => value(t.propose(id, &repair).ok_or_else(none)?),
            Job::Compare { id, points } => {
                let list: Vec<(u32, crate::points::PointRow)> = {
                    let e = self.editor();
                    let all = &e.doc().entities;
                    let good = points.iter().filter(|i| (**i as usize) < all.len()).map(|i| (*i, all.get(*i as usize)));
                    good.filter(|(_, r)| r.kind() == Kind::Point && !r.is_deleted())
                        .map(|(i, r)| (i, row(&r)))
                        .filter(|r| r.1.z.is_some())
                        .collect()
                };
                if list.is_empty() {
                    return Err(TaskError::new("survey_points", ""));
                }
                let p: Vec<P3> = list.iter().map(|(_, r)| [r.at[0], r.at[1], r.z.unwrap_or(f64::NAN)]).collect();
                let c = t.compare(id, &p).ok_or_else(none)?;
                let mut rows: Vec<(f64, Value)> = list
                    .iter()
                    .zip(&c.differences)
                    .filter_map(|((i, r), d)| Some((d.as_ref()?.abs(), json!([i, r.name, r.at[0], r.at[1], r.z, d]))))
                    .collect();
                rows.sort_by(|a, b| b.0.total_cmp(&a.0));
                let rows: Vec<Value> = rows.into_iter().map(|r| r.1).collect();
                Ok(json!({ "count": c.count, "outside": c.outside, "mean": c.mean, "rms": c.rms, "max": c.max, "rows": rows }))
            }
            Job::Water { id, x, y, layer } => {
                let p = t.water(id, x, y);
                if p.len() < 2 {
                    return Err(TaskError::new("water_none", ""));
                }
                let length: f64 = p.windows(2).map(|w| hypot(w[1][0] - w[0][0], w[1][1] - w[0][1])).sum();
                let mut ids = vec![];
                if let Some(l) = layer.filter(|l| !l.trim().is_empty()) {
                    let e = Entity { layer: Some(l.trim().to_owned()), ..polyline(&p, false) };
                    ids = self.editor().commit_on(vec![], &[e], &[(l.trim(), 0xFF3A_9BDC)])?;
                }
                Ok(json!({ "path": p, "length": length, "drop": p[0][2] - p[p.len() - 1][2], "ids": ids }))
            }
            Job::Rings { ids } => {
                let rings: Vec<Vec<P2>> = self
                    .paths(&ids)
                    .into_iter()
                    .filter(|p| p.len() > 3 && hypot(p[0][0] - p[p.len() - 1][0], p[0][1] - p[p.len() - 1][1]) < 1e-3)
                    .map(|p| p[..p.len() - 1].iter().map(|p| [p[0], p[1]]).collect())
                    .collect();
                if rings.is_empty() {
                    return Err(TaskError::new("closed_line", ""));
                }
                value(rings)
            }
            Job::Lines { ids, id } => {
                let ground = t.surface(id);
                let level = |p: &P3| {
                    let z = if p[2].is_nan() { ground.as_ref().map_or(f64::NAN, |g| g.z_at(p[0], p[1])) } else { p[2] };
                    [p[0], p[1], z]
                };
                let lines: Vec<Vec<P3>> =
                    self.paths(&ids).iter().filter_map(|p| filled(&p.iter().map(level).collect::<Vec<_>>())).collect();
                if lines.is_empty() {
                    return Err(TaskError::new("line_level", ""));
                }
                value(lines)
            }
            Job::Grade { ids, from, to } => {
                let mut missing = false;
                let mut new = std::collections::HashMap::new();
                {
                    let e = self.editor();
                    let all = &e.doc().entities;
                    for i in ids.iter().filter(|i| (**i as usize) < all.len()) {
                        let r = all.get(*i as usize);
                        if r.is_deleted() || r.kind() == Kind::Line {
                            continue;
                        }
                        let Some((corners, _)) = line(&r) else { continue };
                        let end = |given: Option<f64>, own: f64| given.or(Some(own)).filter(|z| z.is_finite());
                        let (Some(a), Some(b)) = (end(from, corners[0][2]), end(to, corners[corners.len() - 1][2])) else {
                            missing = true;
                            continue;
                        };
                        new.insert(*i, graded(&corners, a, b));
                    }
                }
                if new.is_empty() {
                    return Err(TaskError::new(if missing { "line_level" } else { "closed_line" }, ""));
                }
                let mut list: Vec<(u32, Vec<P3>)> = new.into_iter().collect();
                list.sort_by_key(|l| l.0);
                let ids: Vec<u32> = list.iter().map(|l| l.0).collect();
                let mut next = list.into_iter();
                let ids = self.editor().edit(&ids, |e| {
                    let Some((_, p)) = next.next() else { return false };
                    let closed = e.i.first().is_some_and(|f| f & 1 != 0);
                    let n = polyline(&p, closed);
                    (e.kind, e.f, e.i, e.ocs_z) = (n.kind, n.f, n.i, 0.0);
                    true
                })?;
                Ok(json!({ "ids": ids }))
            }
            Job::Contours => {
                let doc = t.contour_document().ok_or_else(none)?;
                self.place_document(&doc)
            }
            Job::Legend { at, row, title } => {
                let bands = t.level_bands().ok_or_else(none)?;
                if !(row.is_finite() && row > 0.0) || !at.iter().all(|v| v.is_finite()) {
                    return Err(TaskError::new("invalid", ""));
                }
                let list = legend(&bands, at, row, &title);
                let ids = self.editor().commit_on(vec![], &list, &[(LEGEND, 0xFFFF_FFFF)])?;
                Ok(json!({ "ids": ids }))
            }
            Job::Simplify { id, most, path, layer, dry } => {
                if !(most.is_finite() && most > 0.0) {
                    return Err(TaskError::new("invalid", most));
                }
                let was = t.surface(id).ok_or_else(none)?;
                let (before, points) = (was.m.triangle_count(), was.m.x.len());
                let (tin, far) = t.simplified(id, most).ok_or_else(none)?;
                let after = tin.m.triangle_count();
                match path {
                    _ if dry => {}
                    Some(p) if pegax_landxml::is_path(&p) => {
                        let name = p.file_stem().map_or_else(Default::default, |n| n.to_string_lossy().into_owned());
                        let [date, time] = pegax_landxml::write::now();
                        pegax_io::replace(&p, |out| pegax_landxml::write::write(out, [&date, &time], &[(&name, &tin.m)], &mut []))
                            .map_err(|e| TaskError::new("save_io", e))?;
                    }
                    Some(p) => {
                        pegax_io::save(&p, &pegax_terrain::model_document(&tin, &layer))
                            .map_err(|e| TaskError::new("save_io", format!("{e:?}")))?;
                    }
                    None => drop(self.place_document(&pegax_terrain::model_document(&tin, &layer))?),
                }
                Ok(json!({ "before": before, "after": after, "points": [points, tin.m.x.len()], "deviation": far }))
            }
        }
    }
    /// Belgenin nesnelerini, katman renkleriyle, tek adımda çizime ekler.
    pub(crate) fn place_document(&self, doc: &Document) -> Result<Value, TaskError> {
        let list: Vec<Entity> = doc.entities.iter().map(|e| Entity::of(doc, &e)).collect();
        if list.is_empty() {
            return Err(TaskError::new("nothing_drawn", ""));
        }
        let used = |n: &str| list.iter().any(|e| e.layer.as_deref() == Some(n));
        let layers: Vec<(&str, u32)> = doc.layers.iter().filter(|l| used(&l.name)).map(|l| (&l.name[..], l.color as u32)).collect();
        let ids = self.editor().commit_on(vec![], &list, &layers)?;
        Ok(json!({ "count": list.len(), "ids": ids }))
    }
    fn paths(&self, ids: &[u32]) -> Vec<Vec<P3>> {
        let e = self.editor();
        let t = &e.doc().entities;
        let good = ids.iter().filter(|i| (**i as usize) < t.len()).map(|i| t.get(*i as usize)).filter(|r| !r.is_deleted());
        good.filter_map(|r| line(&r)).map(|l| l.1).collect()
    }
}

const LEGEND: &str = "KOT_LEJANT";
/// Alçaktan yükseğe dolu kutular, kot aralıkları ve alanları.
fn legend(bands: &[Band], at: P2, row: f64, title: &str) -> Vec<Entity> {
    let on = |mut e: Entity, color: Option<u32>| {
        e.layer = Some(LEGEND.into());
        if let Some(c) = color {
            e.true_color = Some(c);
        }
        e
    };
    let text = |x: f64, y: f64, h: f64, s: String| {
        let i = vec![0, 0, 0, pegax_model::NameId::NONE.0 as i32, 0];
        Entity { s: vec![Some(s)], ..Entity::new(Kind::Text, vec![x, y, 0.0, h, 0.0, 1.0, 0.0, 0.0, 0.0], i) }
    };
    let mut out = vec![];
    let mut top = at[1];
    if !title.trim().is_empty() {
        out.push(on(text(at[0], top - 0.8 * row, 0.7 * row, title.trim().to_owned()), None));
        top -= 1.4 * row;
    }
    for (k, b) in bands.iter().rev().enumerate() {
        let (y1, y0) = (top - k as f64 * row, top - (k + 1) as f64 * row);
        let (x0, x1) = (at[0], at[0] + 2.0 * row);
        // SOLID köşeleri çapraz sıradadır
        let solid = [[x0, y0], [x1, y0], [x0, y1], [x1, y1]].iter().flat_map(|p| [p[0], p[1], 0.0]).collect();
        out.push(on(Entity::new(Kind::Solid, solid, vec![]), Some(b.color)));
        let label = format!("{:.2} - {:.2}   {:.0} m²", b.from, b.to, b.area);
        out.push(on(text(x1 + 0.5 * row, y0 + 0.25 * row, 0.5 * row, label), None));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_filled_by_length() {
        let p = [[0.0, 0.0, f64::NAN], [30.0, 0.0, 10.0], [30.0, 40.0, f64::NAN], [90.0, 40.0, 20.0]];
        let z: Vec<f64> = filled(&p).unwrap().iter().map(|p| p[2]).collect();
        assert_eq!(z, [10.0, 10.0, 14.0, 20.0]);
        let z: Vec<f64> = graded(&p, 0.0, 13.0).iter().map(|p| p[2]).collect();
        assert_eq!(z, [0.0, 3.0, 7.0, 13.0]);
        assert!(filled(&[[0.0; 3].map(|_| f64::NAN)]).is_none());
    }
}
