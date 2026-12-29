//! Yolun çizimden kurulması ve çizimle işleri: çizgiden eksen, sıfır çizgisi, ölçüden eksen, bölme, birleştirme, plandan tip,
//! kamulaştırma, as-built. Sonuç yol ayarıdır; arayüz onu yollar listesine koyar, hesap arazi çalışmasındadır.

use crate::cadastre::Land;
use crate::points::line;
use crate::site::Pen;
use crate::task::TaskError;
use crate::Work;
use pegax_cadastre::polygon::{common, overlay, Arcs, Op, Shape};
use pegax_calc::alignment::{Alignment, Pi};
use pegax_calc::profile::Pvi;
use pegax_calc::road::{Design, Road, TypeRange};
use pegax_calc::{bands, splice, trace};
use pegax_edit::prims::El;
use pegax_geom::math::hypot;
use pegax_landxml::{Element, LandXml, P3};
use pegax_model::Kind;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

type P2 = [f64; 2];
/// Art arda çizgilerin uçları bu kadar yakınsa birleşir.
const JOINT: f64 = 0.02;
/// Eksene dik kenar aranan uzaklık.
const WIDEST: f64 = 60.0;
const NEAR: f64 = 25.0;

fn fail(code: &'static str) -> TaskError {
    TaskError::new(code, "")
}

/// Eksenden iki yandaki kenara uzaklık.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
struct Width {
    s: f64,
    sides: [Option<f64>; 2],
}

/// `ids`'teki çizgilerin uç uca eklenmiş parçaları; ilk seçilenin yönünde.
fn chained(list: Vec<Vec<El>>) -> Option<Vec<El>> {
    let ends = |v: &Vec<El>| (v[0].at(0.0), v[v.len() - 1].at(1.0));
    let turn = |v: Vec<El>| v.into_iter().rev().map(|e| e.part(1.0, 0.0)).collect::<Vec<_>>();
    let close = |a: P2, b: P2| hypot(a[0] - b[0], a[1] - b[1]) <= JOINT;
    let mut rest = list.into_iter().filter(|v| !v.is_empty());
    let mut out = rest.next()?;
    let mut rest: Vec<Vec<El>> = rest.collect();
    while !rest.is_empty() {
        let (a, b) = ends(&out);
        let i = rest.iter().position(|v| {
            let (p, q) = ends(v);
            [close(b, p), close(b, q), close(a, p), close(a, q)].contains(&true)
        })?;
        let v = rest.remove(i);
        let (p, q) = ends(&v);
        if close(b, p) {
            out.extend(v);
        } else if close(b, q) {
            out.extend(turn(v));
        } else {
            let mut v = if close(a, q) { v } else { turn(v) };
            v.extend(out);
            out = v;
        }
    }
    Some(out)
}

fn design(r: &Road, w: Option<&pegax_tin::Tin>) -> Result<Design, TaskError> {
    let ground = |a: &Alignment| {
        w.map_or(vec![], |t| {
            (0..=100)
                .map(|i| a.length * i as f64 / 100.0)
                .map(|s| (s, a.at(s).p))
                .map(|(s, p)| [s, t.z_at(p[0], p[1])])
                .filter(|p| !p[1].is_nan())
                .collect()
        })
    };
    Design::new(r, ground).map_err(|_| fail("road_problem"))
}

/// Eksenin çizimi ve kurpları; some'ler yol olmaya yetmiyorsa hata.
pub(crate) fn axis(r: &Road) -> Result<Value, TaskError> {
    // eksen kottan bağımsızdır; zemini olmayan çizimde de görünür
    let level = |a: &Alignment| vec![[0.0, 0.0], [a.length, 0.0]];
    let a = Design::new(r, level).map_err(|_| fail("road_problem"))?.alignment;
    let points: Vec<P2> = a.stations(0.02).into_iter().map(|s| a.at(s).p).collect();
    let curves: Vec<Value> =
        a.curves.iter().map(|c| json!({ "at": c.at, "r": c.r, "ls": c.ls, "mid": a.at((c.ts + c.st) / 2.0).p })).collect();
    Ok(json!({ "axis": points, "length": a.length, "curves": curves }))
}

/// Yazıdaki kot: `921.35`, `+921,35`, `KOT: 921.35`.
fn level(s: &str) -> Option<f64> {
    let t = s.trim().trim_start_matches(|c: char| c.is_alphabetic() || ": =+".contains(c)).replace(',', ".");
    let good = t.contains('.') && t.trim().len() >= 3;
    t.trim().parse().ok().filter(|z: &f64| good && z.is_finite())
}
/// Km yazısı: `0+120`, `Km 1+234.56`.
fn station(s: &str) -> Option<f64> {
    let t = s.trim().trim_start_matches(|c: char| c.is_alphabetic() || ".: =".contains(c));
    let (a, b) = t.split_once('+')?;
    let b = b.trim().replace(',', ".");
    let digits = b.split('.').next()?.len() == 3;
    let (a, b): (u32, f64) = (a.trim().parse().ok()?, b.parse().ok()?);
    digits.then_some(a as f64 * 1000.0 + b)
}
fn named(s: &str) -> bool {
    let t = s.to_lowercase().replace('\u{307}', "");
    ["yol", "sok", "cad", "bulv", "blv", "street", "road", "avenue"]
        .iter()
        .any(|k| t.split(|c: char| !c.is_alphabetic()).any(|w| w.starts_with(k)))
}

impl Work {
    fn elements(&self, ids: &[u32]) -> Vec<Vec<El>> {
        let e = self.editor();
        ids.iter().filter_map(|i| pegax_edit::to_track(&e.entity(*i).ok()?)).map(|t| t.els).collect()
    }
    /// Çizgi ve yaylardan güzergâh: yaylar kurp, kırıklar some olur.
    pub(crate) fn route_from(&self, ids: &[u32]) -> Result<Value, TaskError> {
        let els = chained(self.elements(ids)).ok_or_else(|| fail("road_apart"))?;
        let up = |p: P2| -> P3 { [p[0], p[1], f64::NAN] };
        let elements = els
            .iter()
            .map(|e| match e {
                El::Seg(a, b) => Element::Line([up(*a), up(*b)]),
                El::Arc(a) => Element::Curve { a: up(e.at(0.0)), b: up(e.at(1.0)), c: up(a.c), r: Some(a.r), left: Some(a.sweep > 0.0) },
            })
            .collect();
        let x = LandXml { alignments: vec![pegax_landxml::Alignment { elements, ..Default::default() }], ..Default::default() };
        let r = x.routes().into_iter().next().ok_or_else(|| fail("road_apart"))?;
        if let Some(o) = r.obstacle {
            return Err(TaskError::new("road_shape", serde_json::to_value(o).map_err(|e| TaskError::new("internal", e))?));
        }
        Ok(json!({ "pis": r.pis, "arcs": els.iter().filter(|e| matches!(e, El::Arc(_))).count() }))
    }
    pub(crate) fn route_zero(&self, a: P2, b: P2, grade: f64) -> Result<Value, TaskError> {
        if !(grade > 0.0 && grade <= 50.0) {
            return Err(TaskError::new("invalid", grade));
        }
        let g = self.current_terrain().ground().ok_or_else(|| fail("site_no_ground"))?;
        let l = trace::zero_line(&g, a, b, grade / 100.0).ok_or_else(|| fail("road_no_zero"))?;
        // some'ler, çizginin 5 m'lik sadeleşmişidir
        let plan: Vec<P2> = l.iter().map(|p| [p[0], p[1]]).collect();
        let pis = pegax_calc::raster::simplify(&plan, 5.0);
        let length: f64 = plan.windows(2).map(|w| hypot(w[1][0] - w[0][0], w[1][1] - w[0][1])).sum();
        Ok(
            json!({ "line": l, "length": length, "pis": pis.iter().map(|p| Pi { x: p[0], y: p[1], r: Some(0.0), ..Default::default() }).collect::<Vec<_>>() }),
        )
    }
    /// Seçilen noktalardan ya da çizginin köşelerinden en uygun eksen.
    pub(crate) fn route_fit(&self, ids: &[u32], tolerance: f64) -> Result<Value, TaskError> {
        let (mut p, mut names): (Vec<P2>, Vec<String>) = (vec![], vec![]);
        {
            let e = self.editor();
            let t = &e.doc().entities;
            for r in ids.iter().filter(|i| (**i as usize) < t.len()).map(|i| t.get(*i as usize)) {
                if r.kind() == Kind::Point {
                    p.push([r.f()[0], r.f()[1]]);
                    names.push(r.str(0).unwrap_or_default().to_owned());
                } else if let Some((c, _)) = line(&r) {
                    p.extend(c.iter().map(|c| [c[0], c[1]]));
                    names.resize(p.len(), String::new());
                }
            }
        }
        // seçim sırası ölçü sırası olmayabilir: en uzak uçtan en yakın komşuya
        let order = ordered(&p);
        let q: Vec<P2> = order.iter().map(|i| p[*i]).collect();
        let f = trace::fit(&q, tolerance).ok_or_else(|| fail("road_no_fit"))?;
        let rows: Vec<Value> =
            order.iter().zip(&f.residuals).map(|(i, r)| json!({ "name": names[*i], "at": p[*i], "s": r[0], "off": r[1] })).collect();
        let most = f.residuals.iter().map(|r| r[1].abs()).fold(0.0, f64::max);
        Ok(json!({ "pis": f.pis, "rms": f.rms, "most": most, "rows": rows }))
    }
    pub(crate) fn route_through(&self, r: &Road, at: usize, q: P2) -> Result<Value, TaskError> {
        // klotoid boyları kullanılanlardır
        let d = design(r, self.current_terrain().ground().as_deref())?;
        let mut pis = r.pis.clone();
        d.alignment.curves.iter().for_each(|c| (pis[c.at].ls, pis[c.at].ls2, pis[c.at].r) = (Some(c.ls), Some(c.ls2), Some(c.r)));
        let r = trace::radius_through(&pis, at, q).ok_or_else(|| fail("road_no_radius"))?;
        Ok(json!({ "r": r }))
    }
    pub(crate) fn route_measure(&self, r: &Road) -> Result<Value, TaskError> {
        let g = self.current_terrain().ground().ok_or_else(|| fail("site_no_ground"))?;
        let t = pegax_calc::earthwork::table(&design(r, Some(&g))?, &g);
        Ok(json!({ "cut": t.cut, "fill": t.fill }))
    }
    pub(crate) fn route_split(&self, r: &Road, s: f64) -> Result<Value, TaskError> {
        let d = design(r, self.current_terrain().ground().as_deref())?;
        splice::split(r, &d, s).map(|p| json!({ "parts": p })).map_err(spliced)
    }
    pub(crate) fn route_join(&self, r: [&Road; 2]) -> Result<Value, TaskError> {
        let g = self.current_terrain().ground();
        let (a, b) = (design(r[0], g.as_deref())?, design(r[1], g.as_deref())?);
        splice::join(r, [&a, &b]).map(|(r, shift)| json!({ "road": r, "shift": shift })).map_err(spliced)
    }
    pub(crate) fn route_bands(&self, road: Option<u32>) -> Result<Value, TaskError> {
        let w = self.current_terrain().works_of(road).ok_or_else(|| fail("road_none"))?;
        let start = w.design().start;
        let list = bands::bands(w.design(), &w.works.issues).into_iter().map(|(b, mut c)| {
            c.iter_mut().for_each(|c| (c.s0, c.s1) = (c.s0 + start, c.s1 + start));
            json!({ "band": b, "cells": c })
        });
        Ok(list.collect())
    }

    /// Eksene dik, iki yanda ilk kenar çizgisi.
    fn widths(&self, a: &Alignment, layer: &str, step: f64) -> Vec<Width> {
        let e = self.editor();
        let land = Land { editor: &e, arcs: Arcs::default() };
        let t = &e.doc().entities;
        let edges: Vec<[P2; 2]> = land
            .ids(layer)
            .into_iter()
            .filter_map(|i| line(&t.get(i as usize)))
            .flat_map(|(_, p)| p.windows(2).map(|w| [[w[0][0], w[0][1]], [w[1][0], w[1][1]]]).collect::<Vec<_>>())
            .collect();
        let n = (a.length / step).floor() as usize;
        let mut at: Vec<f64> = (0..=n).map(|i| i as f64 * step).collect();
        if a.length - at[n] > 0.01 {
            at.push(a.length);
        }
        at.iter()
            .map(|s| {
                let q = a.at(*s);
                let mut w = Width { s: *s, ..Default::default() };
                for [p, r] in &edges {
                    // çizginin uzaklık (sağ +) ve boyuna değeri
                    let of = |v: &P2| {
                        let d = [v[0] - q.p[0], v[1] - q.p[1]];
                        [d[0] * q.u[1] - d[1] * q.u[0], d[0] * q.u[0] + d[1] * q.u[1]]
                    };
                    let (a, b) = (of(p), of(r));
                    if (a[1] > 1e-6 && b[1] > 1e-6) || (a[1] < -1e-6 && b[1] < -1e-6) || a[1] == b[1] {
                        continue;
                    }
                    let off = a[0] + (b[0] - a[0]) * a[1] / (a[1] - b[1]);
                    let side = (off > 0.0) as usize;
                    if off.abs() > 0.2 && off.abs() < WIDEST && w.sides[side].is_none_or(|o| off.abs() < o) {
                        w.sides[side] = Some(off.abs());
                    }
                }
                w
            })
            .collect()
    }
    /// Plandaki kenarlardan km aralıklarına tip. Bir yanı bulunmayan ya da iki yanı farklı olan yerler `unsure`'dadır.
    pub(crate) fn route_types(&self, r: &Road, layer: &str, step: f64, tolerance: f64) -> Result<Value, TaskError> {
        if !((0.5..=500.0).contains(&step) && tolerance > 0.0 && tolerance <= 5.0) {
            return Err(fail("invalid"));
        }
        let d = design(r, self.current_terrain().ground().as_deref())?;
        let widths = self.widths(&d.alignment, layer, step);
        // bir yanın şerit genişliği; emin olunmayan yerde elde olanın değeri
        let of = |w: &Width| match w.sides {
            [Some(a), Some(b)] => Some(((a + b) / 2.0, (a - b).abs() <= tolerance)),
            [a, b] => a.or(b).map(|a| (a, false)),
        };
        let mut types: Vec<TypeRange> = vec![];
        let mut unsure = vec![];
        let mut last: Option<(f64, usize)> = None;
        for w in &widths {
            let s = w.s + d.start;
            let Some((v, sure)) = of(w) else {
                unsure.push(json!({ "s": s, "sides": w.sides }));
                continue;
            };
            if !sure {
                unsure.push(json!({ "s": s, "sides": w.sides }));
            }
            match last {
                Some((mean, n)) if (v - mean).abs() <= tolerance => {
                    last = Some(((mean * n as f64 + v) / (n + 1) as f64, n + 1));
                }
                _ => {
                    last = Some((v, 1));
                    // değişim iki ölçü arasındadır
                    let from = if types.is_empty() { d.start } else { s - step / 2.0 };
                    if let Some(t) = types.last_mut() {
                        t.s1 = from;
                    }
                    types.push(TypeRange {
                        s0: from,
                        s1: d.start + d.alignment.length,
                        transition: if types.is_empty() { 0.0 } else { step },
                        ..Default::default()
                    });
                }
            }
            let mean = last.map_or(v, |l| l.0);
            // 5 cm'ye yuvarlanır
            types.last_mut().expect("bir tip var").lanes = Some((mean * 20.0).round() / 20.0);
        }
        if types.is_empty() {
            return Err(TaskError::new("road_no_edge", layer));
        }
        types.iter_mut().for_each(|t| t.name = format!("{:.2}", t.lanes.unwrap_or(0.0)));
        Ok(json!({ "types": types, "unsure": unsure, "count": widths.len() }))
    }

    /// Şev uçlarından `margin` dışarıda kamulaştırma sınırı ve parsellerden aldığı alan.
    pub(crate) fn expropriate(&self, road: Option<u32>, margin: f64, parcels: &str, draw: Option<&str>) -> Result<Value, TaskError> {
        if !(0.0..=100.0).contains(&margin) {
            return Err(TaskError::new("invalid", margin));
        }
        let w = self.current_terrain().works_of(road).ok_or_else(|| fail("road_none"))?;
        let a = &w.design().alignment;
        // şevi açık kalan yerde platform kenarı
        let mut open = vec![];
        let rows: Vec<[P2; 2]> = w
            .works
            .table
            .rows
            .iter()
            .map(|r| {
                let q = a.at(r.s);
                if r.toes.iter().any(|t| t.is_nan()) {
                    open.push(r.s + w.design().start);
                }
                [0, 1].map(|i| q.aside(if r.toes[i].is_nan() { r.edges[i] } else { r.toes[i] } + [-margin, margin][i]))
            })
            .collect();
        // kurpta kesişebilen dilimler birleştirilir
        let quads: Vec<Shape> = rows.windows(2).filter_map(|w| Shape::new(vec![vec![w[0][0], w[0][1], w[1][1], w[1][0]]])).collect();
        let whole = overlay(&quads, &[], Op::Union);
        let e = self.editor();
        let mut land = Land { editor: &e, arcs: Arcs::default() };
        let list = land.closed(parcels);
        let texts = land.texts(parcels);
        let mut out = vec![];
        for (n, (id, s, area)) in list.iter().enumerate() {
            let parts: Vec<Shape> = whole.iter().flat_map(|t| common(s, t)).collect();
            let taken: f64 = parts.iter().map(Shape::area).sum();
            if taken < 0.005 {
                continue;
            }
            let name = texts.iter().find(|t| s.contains(t.1)).map_or_else(|| format!("#{}", n + 1), |t| t.2.replace('_', " "));
            out.push(json!({ "id": id, "name": name, "area": area, "taken": taken, "left": area - taken, "rings": parts.iter().flat_map(|p| &p.0).collect::<Vec<_>>() }));
        }
        drop(e);
        let rings: Vec<&Vec<P2>> = whole.iter().flat_map(|s| &s.0).collect();
        if let Some(layer) = draw {
            self.commit(layer, |pen: &mut Pen| rings.iter().for_each(|r| pen.path("SINIR", r, true, |_| 0.0)))?;
        }
        Ok(json!({ "area": whole.iter().map(Shape::area).sum::<f64>(), "rings": rings, "parcels": out, "open": open }))
    }

    /// Vaziyet planındaki eksen, kenar ve kotlardan yapılmış yol; `against` verilirse uygulama projesiyle farkı.
    pub(crate) fn as_built(&self, q: &AsBuilt) -> Result<Value, TaskError> {
        if !(1.0..=1000.0).contains(&q.step) {
            return Err(fail("invalid"));
        }
        let axis = self.route_from(&q.axis)?;
        let pis: Vec<Pi> = serde_json::from_value(axis["pis"].clone()).map_err(|e| TaskError::new("internal", e))?;
        let a = Alignment::new(&pis, || 100.0, |_| 0.0).map_err(|_| fail("road_problem"))?;
        let on = |p: P2, most: f64| {
            let (s, off) = a.project(p);
            let foot = a.at(s).p;
            (off.abs() <= most && (hypot(p[0] - foot[0], p[1] - foot[1]) - off.abs()).abs() < 0.01).then_some((s, off))
        };
        // yazılar bütün katmanlarda, kotlar verilen katmanda (boşsa hepsinde)
        let mut kms: Vec<[f64; 2]> = vec![];
        let mut names: Vec<(f64, String)> = vec![];
        let mut levels: Vec<[f64; 3]> = vec![];
        {
            let e = self.editor();
            let land = Land { editor: &e, arcs: Arcs::default() };
            let doc = e.doc();
            for i in e.on_layers(&[]) {
                let r = doc.entities.get(i as usize);
                let own = q.levels.trim().is_empty() || doc.name(r.layer()).is_some_and(|n| n.eq_ignore_ascii_case(q.levels.trim()));
                if r.kind() == Kind::Point {
                    if let Some((s, off)) = on([r.f()[0], r.f()[1]], NEAR).filter(|_| own && r.f()[2] != 0.0 && !r.f()[2].is_nan()) {
                        levels.push([s, off, r.f()[2]]);
                    }
                    continue;
                }
                let Some((_, at, text)) = land.text(i) else { continue };
                let text = text.replace('_', " ");
                // kot yazısı, noktasının yanında durur: yerleştirme noktası okunur
                let place = [r.f()[0], r.f()[1]];
                if let Some(km) = station(&text) {
                    kms.extend(on(place, NEAR).map(|p| [p.0, km]));
                } else if let Some(z) = level(&text).filter(|_| own) {
                    levels.extend(on(place, NEAR).map(|p| [p.0, p.1, z]));
                } else if named(&text) {
                    names.extend(on(at, NEAR).map(|p| (p.1.abs(), text)));
                }
            }
        }
        // en yakın km yazısı; yazılar birbirini tutmuyorsa söylenir
        kms.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let start = kms.first().map(|k| k[1] - k[0]);
        let spread = kms.iter().map(|k| (k[1] - k[0] - start.unwrap_or(0.0)).abs()).fold(0.0, f64::max);
        let start = start.map(|s| (s * 100.0).round() / 100.0);
        let name = names.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1);
        if levels.is_empty() {
            return Err(fail("road_no_level"));
        }
        let widths = if q.edges.trim().is_empty() { vec![] } else { self.widths(&a, &q.edges, q.step) };
        let base = start.unwrap_or(0.0);
        let n = (a.length / q.step).floor() as usize;
        let mut at: Vec<f64> = (0..=n).map(|i| i as f64 * q.step).collect();
        if a.length - at[n] > 0.01 {
            at.push(a.length);
        }
        let main = q.against.map(|id| self.current_terrain().works_of(Some(id)).ok_or_else(|| fail("road_none"))).transpose()?;
        let (mut rows, mut pvis) = (vec![], vec![]);
        for (k, s) in at.iter().enumerate() {
            // kesit: yarım aralık içindeki kotlar, uzaklık sırasıyla
            let mut points: Vec<[f64; 2]> = levels.iter().filter(|l| (l[0] - s).abs() <= q.step / 2.0).map(|l| [l[1], l[2]]).collect();
            points.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let z = axis_level(&levels, *s, q.step);
            pvis.extend(z.map(|z| Pvi { s: s + base, z, l: Some(0.0), ..Default::default() }));
            let place = a.at(*s).p;
            let from = main.as_ref().map(|w| {
                let d = w.design();
                let (t, off) = d.alignment.project(place);
                json!({ "s": t + d.start, "off": off, "z": d.profile.z(t), "dz": z.map(|z| z - d.profile.z(t)) })
            });
            rows.push(json!({ "s": s + base, "z": z, "points": points, "edges": widths.get(k).map(|w| w.sides), "design": from }));
        }
        // kot bulunmayan ara yer, komşularının arasındadır; en az iki kot gerekir
        if pvis.len() < 2 {
            return Err(fail("road_no_level"));
        }
        let half: Vec<f64> = widths.iter().filter_map(|w| Some((w.sides[0]? + w.sides[1]?) / 2.0)).collect();
        let lanes = (!half.is_empty()).then(|| (half.iter().sum::<f64>() / half.len() as f64 * 20.0).round() / 20.0);
        let road = Road { pis, pvis, start: base, lanes, shoulder: lanes.map(|_| 0.0), ..Default::default() };
        Ok(json!({ "road": road, "name": name, "km": start, "spread": spread, "levels": levels.len(), "rows": rows }))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AsBuilt {
    /// eksen çizgileri
    pub axis: Vec<u32>,
    /// kenar çizgilerinin katmanı; boşsa kenar aranmaz
    #[serde(default)]
    pub edges: String,
    /// kot yazılarının ya da noktalarının katmanı; boşsa hepsi
    #[serde(default)]
    pub levels: String,
    pub step: f64,
    /// uygulama projesi
    #[serde(default)]
    pub against: Option<u32>,
}

/// `s`'deki eksen kotu: eksene en yakın kotlar arasında; bir yanda kot yoksa öteki yanınki yakınsa kullanılır.
fn axis_level(levels: &[[f64; 3]], s: f64, step: f64) -> Option<f64> {
    // eksendeki kotlar önceliklidir
    let least = levels.iter().map(|l| l[1].abs()).fold(f64::INFINITY, f64::min);
    let on = || levels.iter().filter(|l| l[1].abs() <= least + 0.5);
    let before = on().filter(|l| l[0] <= s + 1e-6).max_by(|a, b| a[0].total_cmp(&b[0]));
    let after = on().filter(|l| l[0] >= s - 1e-6).min_by(|a, b| a[0].total_cmp(&b[0]));
    match (before, after) {
        (Some(a), Some(b)) if b[0] - a[0] < 1e-6 => Some(a[2]),
        (Some(a), Some(b)) => Some(a[2] + (b[2] - a[2]) * (s - a[0]) / (b[0] - a[0])),
        (Some(a), None) | (None, Some(a)) => ((a[0] - s).abs() <= step / 2.0).then_some(a[2]),
        _ => None,
    }
}
/// Birbirine en uzak iki noktadan birinden başlayıp hep en yakın komşuya giden sıra. Girdi zaten sıralıysa değişmez.
fn ordered(p: &[P2]) -> Vec<usize> {
    let far =
        |a: P2| (0..p.len()).max_by(|i, j| hypot(p[*i][0] - a[0], p[*i][1] - a[1]).total_cmp(&hypot(p[*j][0] - a[0], p[*j][1] - a[1])));
    let Some(end) = p.first().and_then(|a| far(*a)).and_then(|i| far(p[i])) else { return vec![] };
    let mut left: Vec<usize> = (0..p.len()).collect();
    let mut out = vec![left.swap_remove(end)];
    while !left.is_empty() {
        let q = p[out[out.len() - 1]];
        let d = |i: &usize| hypot(p[*i][0] - q[0], p[*i][1] - q[1]);
        let k = (0..left.len()).min_by(|i, j| d(&left[*i]).total_cmp(&d(&left[*j]))).unwrap_or(0);
        out.push(left.swap_remove(k));
    }
    if out[0] > out[out.len() - 1] {
        out.reverse();
    }
    out
}
fn spliced(f: splice::Fault) -> TaskError {
    match f {
        splice::Fault::Outside => fail("road_split_end"),
        splice::Fault::Spiral(a, b) => TaskError::new("road_split_spiral", format!("{a:.2} – {b:.2}")),
        splice::Fault::Apart(d) => TaskError::new("road_join_apart", format!("{d:.2}")),
        splice::Fault::Bent(d) => TaskError::new("road_join_bent", format!("{d:.2}")),
        splice::Fault::Step(d) => TaskError::new("road_join_level", format!("{d:.3}")),
    }
}
