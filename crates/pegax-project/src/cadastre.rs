//! Kadastro ve imar modülünün çizimle bağı: parseller çizimin bir katmanındaki kapalı çizgilerden (ya da çizgi ağından) bulunur,
//! adları içlerine düşen yazılardandır.

use crate::task::{value, TaskError};
use crate::Work;
use pegax_cadastre::arrange::{self, Entry, Lot};
use pegax_cadastre::polygon::{apart, common, curved_area, knit, Arcs, Box4};
use pegax_cadastre::split::{self, By, Way};
use pegax_cadastre::{faces, limits, overlay, Op, Shape, P2};
use pegax_edit::prims::{self, El, Prim};
use pegax_edit::Editor;
use pegax_geom::math::{cos, hypot, sin};
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

/// Çizimde bu kadar kaçıklık aynı köşe sayılır, m.
const TOL: f64 = 0.001;
/// Bundan küçük ortak alan (m²) sınır kıymığıdır.
const SLIVER: f64 = 0.01;
/// Arayüze giden satır ve önizleme köşesi.
const ROWS: usize = 5000;
const VERTICES: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// parsel katmanı ve parsel numaralarının katmanı (boşsa aynı katman)
    pub parcels: String,
    pub names: String,
    /// parseller kapalı çizilmemiş: çizgi ağından bulunur
    pub network: bool,
    /// `parsel alan [terk=m²] [muaf]` satırları: tapu yüzölçümleri
    pub titles: String,
    /// köşe konum doğruluğu, m; 0 arşiv onaylı koordinat
    pub accuracy: f64,
    /// kamulaştırma alanının katmanı; boşsa yolun şev uçları, `margin` m dışa
    pub zone: String,
    pub margin: f64,
    /// 18. madde: umumi ve kamu hizmet alanları, düzenleme sınırı (boşsa hepsinin birleşimi), imar parselleri
    pub public: Vec<String>,
    pub site: String,
    pub plots: String,
    pub plot_names: String,
    /// en büyük kesinti, %
    pub limit: f64,
    /// elle dağıtım: `parsel imarParseli m²` satırları
    pub lots: String,
}
impl Default for Settings {
    fn default() -> Settings {
        Settings {
            parcels: String::new(),
            names: String::new(),
            network: false,
            titles: String::new(),
            accuracy: 0.0,
            zone: String::new(),
            margin: 0.0,
            public: vec![],
            site: String::new(),
            plots: String::new(),
            plot_names: String::new(),
            limit: 100.0 * arrange::LIMIT,
            lots: String::new(),
        }
    }
}
impl Settings {
    fn valid(&self) -> bool {
        (0.0..=100.0).contains(&self.accuracy) && (0.0..=1000.0).contains(&self.margin) && (0.0..=100.0).contains(&self.limit)
    }
}

/// `draw`: sonucun çizileceği katman; yoksa yalnız hesaplanır.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    List {
        settings: Settings,
    },
    /// `at` noktasını içeren parseli böler; çizilince eski parselin yerini parçalar alır.
    Split {
        settings: Settings,
        at: P2,
        /// başlangıç doğrusu; yoksa `at`'a en yakın kenar, yakın ucundan. Noktadan bölmede `near` m içindeki köşe tutulur.
        line: Option<[P2; 2]>,
        #[serde(default)]
        near: f64,
        way: Way,
        by: By,
        sizes: Vec<f64>,
        draw: bool,
    },
    Merge {
        settings: Settings,
        at: Vec<P2>,
        draw: bool,
    },
    Taking {
        settings: Settings,
        draw: Option<String>,
    },
    Arrange {
        settings: Settings,
        draw: Option<String>,
    },
}

struct Parcel {
    name: String,
    /// yazıdan gelen ad mı
    named: bool,
    shape: Shape,
    area: f64,
    /// kapalı çizgisi ve ad yazısı
    id: Option<u32>,
    text: Option<u32>,
}

/// Kutuları değen ikililer (soldan süpürme).
fn meets(a: &[Box4], b: &[Box4]) -> Vec<(usize, usize)> {
    let mut all: Vec<(f64, bool, usize)> = a.iter().enumerate().map(|(i, r)| (r[0], false, i)).collect();
    all.extend(b.iter().enumerate().map(|(i, r)| (r[0], true, i)));
    all.sort_by(|p, q| p.0.total_cmp(&q.0));
    let (mut live_a, mut live_b, mut out): (Vec<usize>, Vec<usize>, _) = (vec![], vec![], vec![]);
    for (x, second, i) in all {
        if second {
            live_a.retain(|k| a[*k][2] >= x);
            out.extend(live_a.iter().filter(|k| !apart(&a[**k], &b[i])).map(|k| (*k, i)));
            live_b.push(i);
        } else {
            live_b.retain(|k| b[*k][2] >= x);
            out.extend(live_b.iter().filter(|k| !apart(&a[i], &b[**k])).map(|k| (i, *k)));
            live_a.push(i);
        }
    }
    out
}

/// Çizimin çokgenleri.
pub(crate) struct Land<'a> {
    pub editor: &'a Editor,
    pub arcs: Arcs,
}
impl Land<'_> {
    pub fn ids(&self, layer: &str) -> Vec<u32> {
        let doc = self.editor.doc();
        let on = |i: &u32| doc.name(doc.entities.get(*i as usize).layer()).is_some_and(|n| n.eq_ignore_ascii_case(layer.trim()));
        self.editor.on_layers(&[]).into_iter().filter(on).collect()
    }
    /// Nesnenin (x, y, kabarıklık) köşeleri; kapalı bir çizgi değilse yok.
    fn ring(&self, i: u32) -> Option<Vec<[f64; 3]>> {
        let doc = self.editor.doc();
        if !matches!(doc.entities.get(i as usize).kind(), Kind::LwPolyline | Kind::Polyline | Kind::Circle) {
            return None;
        }
        let mut v: Vec<[f64; 3]> = vec![];
        let mut last = [f64::NAN; 2];
        for p in prims::of(doc, i as usize) {
            let Prim::Curve { el, .. } = p else { continue };
            let parts = match el {
                El::Arc(a) if a.sweep.abs() > 3.2 => vec![el.part(0.0, 0.5), el.part(0.5, 1.0)],
                _ => vec![el],
            };
            for e in parts {
                let a = e.at(0.0);
                let k = if let El::Arc(a) = e { sin(a.sweep / 4.0) / cos(a.sweep / 4.0) } else { 0.0 };
                v.push([a[0], a[1], k]);
                last = e.at(1.0);
            }
        }
        let closed = v.len() > 1 && hypot(last[0] - v[0][0], last[1] - v[0][1]) <= TOL;
        (closed && v.iter().flatten().all(|x| x.is_finite())).then_some(v)
    }
    /// Kapalı çizginin kirişlere bölünmüş hali.
    pub fn outline(&mut self, i: u32) -> Option<Vec<P2>> {
        let v = self.ring(i)?;
        Some(self.arcs.flatten(&v))
    }
    /// Katmandaki kapalı çizgiler; içteki dıştakinin adasıdır.
    pub fn closed(&mut self, layer: &str) -> Vec<(u32, Shape, f64)> {
        let mut out: Vec<(u32, Shape, f64)> = vec![];
        for i in self.ids(layer) {
            let Some(v) = self.ring(i) else { continue };
            let ring = self.arcs.flatten(&v);
            if let Some(s) = Shape::new(vec![ring]).filter(|s| s.area() > SLIVER) {
                out.push((i, s, curved_area(&v).abs()));
            }
        }
        // iki kez çizilmiş sınır
        let key = |s: &(u32, Shape, f64)| {
            let c = s.1.centroid();
            [c[0], c[1], s.2].map(|v| (v * 100.0).round() as i64)
        };
        let mut seen = HashSet::new();
        out.retain(|s| seen.insert(key(s)));
        let boxes: Vec<Box4> = out.iter().map(|s| s.1.bounds()).collect();
        let mut parent: Vec<Option<usize>> = vec![None; out.len()];
        for (a, b) in meets(&boxes, &boxes) {
            let within = a != b && out[b].2 < out[a].2 && out[b].1 .0[0].iter().all(|p| out[a].1.contains(*p));
            // kenarı ortak olan komşu, ada değildir
            if within && out[a].1.contains(out[b].1.label()) && parent[b].is_none_or(|p| out[a].2 < out[p].2) {
                parent[b] = Some(a);
            }
        }
        for (b, p) in parent.iter().enumerate() {
            if let Some(p) = *p {
                let hole: Vec<P2> = out[b].1 .0[0].iter().rev().copied().collect();
                let f = polygon_area(&hole);
                out[p].1 .0.push(hole);
                out[p].2 += f;
            }
        }
        out
    }
    /// Katmanın bütün çizgileri, kirişlere bölünmüş.
    fn lines(&mut self, layer: &str) -> Vec<[P2; 2]> {
        let mut out = vec![];
        for i in self.ids(layer) {
            for p in prims::of(self.editor.doc(), i as usize) {
                let Prim::Curve { el, .. } = p else { continue };
                match el {
                    El::Seg(a, b) => out.push([a, b]),
                    El::Arc(a) => {
                        let n = if a.sweep.abs() > 3.0 { 3 } else { 1 };
                        for k in 0..n {
                            let part = el.part(k as f64 / n as f64, (k + 1) as f64 / n as f64);
                            let (p, q) = (part.at(0.0), part.at(1.0));
                            let t = a.sweep / n as f64 / 4.0;
                            let mut v = self.arcs.flatten(&[[p[0], p[1], sin(t) / cos(t)], [q[0], q[1], 0.0]]);
                            v.dedup();
                            out.extend(v.windows(2).map(|w| [w[0], w[1]]));
                        }
                    }
                }
            }
        }
        out.retain(|l| l.iter().flatten().all(|v| v.is_finite()));
        out
    }
    /// Yazıların yeri ve içeriği.
    pub fn texts(&self, layer: &str) -> Vec<(u32, P2, String)> {
        self.ids(layer).into_iter().filter_map(|i| self.text(i)).collect()
    }
    pub fn text(&self, i: u32) -> Option<(u32, P2, String)> {
        let doc = self.editor.doc();
        let e = doc.entities.get(i as usize);
        if !matches!(e.kind(), Kind::Text | Kind::MText) {
            return None;
        }
        let raw = e.str(0)?;
        let s = if e.kind() == Kind::MText { pegax_model::mtext::parse(raw).text } else { raw.to_owned() };
        // yazının ortası; yerleştirme noktası komşu parselde kalabilir
        let mid = prims::of(doc, i as usize).into_iter().find_map(|p| match p {
            Prim::Area(b) => Some(pegax_edit::centroid(&b)),
            _ => None,
        })?;
        let s = s.split_whitespace().collect::<Vec<_>>().join("_");
        (!s.is_empty()).then_some((i, mid, s))
    }
    fn parcels(&mut self, layer: &str, names: &str, network: bool) -> Result<Vec<Parcel>, TaskError> {
        if layer.trim().is_empty() {
            return Err(TaskError::new("cad_layer", ""));
        }
        let found: Vec<(Option<u32>, Shape, f64)> = if network {
            let lines = self.lines(layer);
            let area = |s: &Shape| s.0.iter().map(|r| curved_area(&self.arcs.curved(r))).sum::<f64>();
            faces::faces(&lines, TOL).into_iter().map(|s| (None, area(&s), s)).map(|(i, a, s)| (i, s, a)).collect()
        } else {
            self.closed(layer).into_iter().map(|(i, s, a)| (Some(i), s, a)).collect()
        };
        if found.is_empty() {
            return Err(TaskError::new("cad_empty", layer.trim()));
        }
        let texts = self.texts(if names.trim().is_empty() { layer } else { names });
        let boxes: Vec<Box4> = found.iter().map(|f| f.1.bounds()).collect();
        let spots: Vec<Box4> = texts.iter().map(|t| [t.1[0], t.1[1], t.1[0], t.1[1]]).collect();
        // rakamlı yazı ada göre önceliklidir, sonra ortaya yakın olan
        let mut best: HashMap<usize, (bool, f64, usize)> = HashMap::new();
        for (p, t) in meets(&boxes, &spots) {
            if found[p].1.contains(texts[t].1) {
                let c = found[p].1.centroid();
                let rank = (!texts[t].2.contains(|c: char| c.is_ascii_digit()), hypot(c[0] - texts[t].1[0], c[1] - texts[t].1[1]), t);
                let b = best.entry(p).or_insert(rank);
                if (rank.0, rank.1) < (b.0, b.1) {
                    *b = rank;
                }
            }
        }
        let mut used: HashMap<String, usize> = HashMap::new();
        let mut out: Vec<Parcel> = vec![];
        for (k, (id, shape, area)) in found.into_iter().enumerate() {
            let text = best.get(&k).map(|b| b.2);
            let base = text.map_or(format!("#{}", k + 1), |t| texts[t].2.clone());
            let n = used.entry(base.clone()).or_default();
            *n += 1;
            let name = if *n > 1 { format!("{base}({n})") } else { base };
            out.push(Parcel { name, named: text.is_some(), shape, area, id, text: text.map(|t| texts[t].0) });
        }
        out.sort_by_cached_key(|p| natural(&p.name));
        Ok(out)
    }
    fn union(&mut self, layer: &str) -> Vec<Shape> {
        let mut s: Vec<Shape> = self.closed(layer).into_iter().map(|c| c.1).collect();
        if s.len() < 2000 {
            knit(&mut s, TOL);
        }
        overlay(&s, &[], Op::Union)
    }
}
fn polygon_area(r: &[P2]) -> f64 {
    pegax_cadastre::polygon::area(r)
}
/// `101/5`, `101/12`'den önce gelsin: sayılar değeriyle.
pub(crate) fn natural(s: &str) -> Vec<(u64, String)> {
    let mut out = vec![(0, String::new())];
    for c in s.chars() {
        let last = out.len() - 1;
        if let (Some(d), true) = (c.to_digit(10), out[last].0 < u64::MAX / 100) {
            if out[last].1.is_empty() && last > 0 {
                out[last].0 = out[last].0 * 10 + d as u64;
            } else {
                out.push((d as u64, String::new()));
            }
        } else {
            out[last].1.push(c);
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Default)]
struct Title {
    area: f64,
    ceded: f64,
    exempt: bool,
}
pub(crate) fn number(s: &str) -> Option<f64> {
    let s = s.trim_end_matches("m²").trim();
    // 1.250,50 ya da 1250.50
    let s = if s.contains(',') { s.replace('.', "").replace(',', ".") } else { s.to_owned() };
    s.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}
pub(crate) fn words(l: &str) -> Vec<&str> {
    l.split(|c: char| c.is_whitespace() || c == ';').filter(|w| !w.is_empty()).collect()
}
/// Tapu satırları ve okunamayan satır numaraları.
fn titles(text: &str) -> (HashMap<String, Title>, Vec<usize>) {
    let (mut out, mut bad) = (HashMap::new(), vec![]);
    for (i, l) in text.lines().enumerate() {
        let w = words(l);
        let Some((name, rest)) = w.split_first() else { continue };
        let read = || {
            let mut t = Title { area: number(rest.first()?).filter(|v| *v > 0.0)?, ..Default::default() };
            for w in &rest[1..] {
                match w.split_once('=') {
                    Some(("terk" | "ceded", v)) => t.ceded = number(v)?,
                    None if ["muaf", "exempt"].contains(w) => t.exempt = true,
                    _ => return None,
                }
            }
            Some(t)
        };
        match read() {
            Some(t) => drop(out.insert((*name).to_owned(), t)),
            None => bad.push(i + 1),
        }
    }
    (out, bad)
}

/// Önizleme halkası: dış sınır ve adalar, kapalı.
fn outline(s: &[Shape], left: &mut usize) -> Vec<Vec<P2>> {
    let mut out = vec![];
    for r in s.iter().flat_map(|s| &s.0) {
        if r.len() > *left {
            break;
        }
        *left -= r.len();
        out.push(r.clone());
    }
    out
}
fn total(s: &[Shape]) -> f64 {
    s.iter().map(Shape::area).sum()
}

impl Work {
    pub(crate) fn cadastre(&self, job: Job) -> Result<Value, TaskError> {
        let s = match &job {
            Job::List { settings }
            | Job::Split { settings, .. }
            | Job::Merge { settings, .. }
            | Job::Taking { settings, .. }
            | Job::Arrange { settings, .. } => settings.clone(),
        };
        if !s.valid() {
            return Err(TaskError::new("invalid", ""));
        }
        let road = matches!(&job, Job::Taking { .. }).then(|| self.strip(s.margin));
        let mut e = self.editor();
        let mut land = Land { editor: &e, arcs: Arcs::default() };
        let parcels = land.parcels(&s.parcels, &s.names, s.network)?;
        let (gone, added, answer) = match job {
            Job::List { .. } => {
                let mut answer = list(&parcels, &s);
                answer["flaws"] = json!(flaws(&parcels));
                (vec![], vec![], answer)
            }
            Job::Split { at, line, near, way, by, sizes, draw, .. } => {
                let p = holding(&parcels, at)?;
                let line = line.unwrap_or_else(|| edge(&p.shape, at, near));
                let parts = split::split(&p.shape, line, way, by, &sizes).map_err(|f| match f {
                    split::Fault::TooMuch(v) => TaskError::new("cad_too_much", format!("{v:.2}")),
                    split::Fault::Unseen => TaskError::new("cad_unseen", ""),
                    split::Fault::Holes => TaskError::new("cad_holes", ""),
                    split::Fault::Invalid => TaskError::new("invalid", ""),
                })?;
                let name = |i: usize| format!("{}-{}", p.name, letter(i));
                let mut left = VERTICES;
                let rows: Vec<Value> = parts
                    .iter()
                    .enumerate()
                    .map(|(i, s)| json!({ "name": name(i), "area": total(s), "parts": s.len(), "at": s[0].label(), "rings": outline(s, &mut left) }))
                    .collect();
                let mut new = vec![];
                if draw {
                    parts
                        .iter()
                        .enumerate()
                        .for_each(|(i, q)| draw_shapes(&mut new, &land, q, &s.parcels, Some((&name(i), &s.name_layer(), 1))));
                }
                let old = if draw { [p.id, p.text].into_iter().flatten().collect() } else { vec![] };
                (old, new, json!({ "name": p.name, "area": p.area, "line": line, "rows": rows }))
            }
            Job::Merge { at, draw, .. } => {
                let mut picked: Vec<&Parcel> = vec![];
                for a in at {
                    let p = holding(&parcels, a)?;
                    if !picked.iter().any(|q| std::ptr::eq(*q, p)) {
                        picked.push(p);
                    }
                }
                let mut shapes: Vec<Shape> = picked.iter().map(|p| p.shape.clone()).collect();
                knit(&mut shapes, TOL);
                let one = overlay(&shapes, &[], Op::Union);
                let name = picked.iter().map(|p| &p.name[..]).collect::<Vec<_>>().join("+");
                let ready = picked.len() > 1 && one.len() == 1;
                if draw && !ready {
                    return Err(TaskError::new("cad_apart", ""));
                }
                let mut new = vec![];
                if draw {
                    draw_shapes(&mut new, &land, &one, &s.parcels, Some((&name, &s.name_layer(), 1)));
                }
                let old = if draw { picked.iter().flat_map(|p| [p.id, p.text]).flatten().collect() } else { vec![] };
                let sum: f64 = picked.iter().map(|p| p.area).sum();
                let rows: Vec<Value> = picked.iter().map(|p| json!({ "name": p.name, "area": p.area, "at": p.shape.label() })).collect();
                (
                    old,
                    new,
                    json!({ "name": name, "area": total(&one), "sum": sum, "ready": ready, "rows": rows, "rings": outline(&one, &mut VERTICES.clone()) }),
                )
            }
            Job::Taking { draw, .. } => {
                let (zone, open) =
                    if s.zone.trim().is_empty() { road.flatten().ok_or(TaskError::new("cad_road", ""))? } else { (land.union(&s.zone), 0) };
                if zone.is_empty() {
                    return Err(TaskError::new("cad_empty", s.zone.trim()));
                }
                let (known, bad) = titles(&s.titles);
                let boxes: Vec<Box4> = parcels.iter().map(|p| p.shape.bounds()).collect();
                let zones: Vec<Box4> = zone.iter().map(Shape::bounds).collect();
                let mut near: Vec<Vec<usize>> = vec![vec![]; parcels.len()];
                meets(&boxes, &zones).into_iter().for_each(|(p, z)| near[p].push(z));
                let (mut rows, mut new, mut left) = (vec![], vec![], VERTICES);
                for (p, z) in parcels.iter().zip(near).filter(|(_, z)| !z.is_empty()) {
                    let z: Vec<Shape> = z.into_iter().map(|k| zone[k].clone()).collect();
                    let taken: Vec<Shape> = overlay(std::slice::from_ref(&p.shape), &z, Op::Both);
                    let taken: Vec<Shape> = taken.into_iter().filter(|s| s.area() > SLIVER).collect();
                    if taken.is_empty() {
                        continue;
                    }
                    let rest = overlay(std::slice::from_ref(&p.shape), &z, Op::Minus).into_iter().filter(|s| s.area() > SLIVER).count();
                    let title = known.get(&p.name).map(|t| t.area);
                    let area = total(&taken);
                    // bütünüyle alınan parselde tapu alanı geçerlidir
                    let area = if rest == 0 { title.unwrap_or(p.area) } else { area };
                    let rings = outline(&taken, &mut left);
                    rows.push(json!({ "name": p.name, "area": p.area, "title": title, "taken": area, "left": title.unwrap_or(p.area) - area, "pieces": rest, "at": taken[0].label(), "rings": rings }));
                    if let Some(l) = &draw {
                        draw_shapes(&mut new, &land, &taken, l, Some((&p.name, l, 1)));
                    }
                }
                (vec![], new, json!({ "rows": rows, "zone": total(&zone), "open": open, "bad": bad }))
            }
            Job::Arrange { draw, .. } => {
                let (r, new) = arranged(&mut land, &parcels, &s, draw.as_deref())?;
                (vec![], new, r)
            }
        };
        if !added.is_empty() {
            let mut gone = gone;
            gone.sort_unstable();
            gone.dedup();
            e.commit(gone, &added)?;
        }
        Ok(answer)
    }

    /// Yolun şev uçları arasındaki şerit, `margin` m genişletilmiş, ve şev ucu bulunamayan kesit sayısı; yol yoksa yok.
    fn strip(&self, margin: f64) -> Option<(Vec<Shape>, usize)> {
        let terrain = self.current_terrain();
        let works = terrain.works()?;
        let [a, b] = &works.works.toes;
        let wide: Vec<Option<[P2; 2]>> = a
            .iter()
            .zip(b)
            .map(|(p, q)| {
                let d = [q[0] - p[0], q[1] - p[1]];
                let l = hypot(d[0], d[1]);
                let u = [d[0] / l * margin, d[1] / l * margin];
                (l > 0.0 && l.is_finite()).then_some([[p[0] - u[0], p[1] - u[1]], [q[0] + u[0], q[1] + u[1]]])
            })
            .collect();
        // keskin kurpta kesitler kesişebilir: dörtgenler tek tek birleştirilir
        let quads: Vec<Shape> = wide
            .windows(2)
            .filter_map(|w| {
                let ([a, b], [c, d]) = (w[0]?, w[1]?);
                Some([Shape::new(vec![vec![a, b, d]]), Shape::new(vec![vec![a, d, c]])])
            })
            .flatten()
            .flatten()
            .collect();
        Some((overlay(&quads, &[], Op::Union), wide.iter().filter(|w| w.is_none()).count()))
    }
}

impl Settings {
    fn name_layer(&self) -> String {
        if self.names.trim().is_empty() { &self.parcels } else { &self.names }.trim().to_owned()
    }
}

fn letter(i: usize) -> String {
    let c = (b'A' + (i % 26) as u8) as char;
    if i < 26 {
        c.to_string()
    } else {
        format!("{c}{}", i / 26)
    }
}

fn holding(list: &[Parcel], at: P2) -> Result<&Parcel, TaskError> {
    list.iter().find(|p| p.shape.contains(at)).ok_or(TaskError::new("cad_nothing", ""))
}

/// Noktaya en yakın dış kenar, yakın ucundan başlayarak; ilk nokta `near` içindeki köşe ya da kenardaki izdüşüm olur.
fn edge(s: &Shape, p: P2, near: f64) -> [P2; 2] {
    let r = &s.0[0];
    let away = |q: P2| hypot(q[0] - p[0], q[1] - p[1]);
    let foot = |i: usize| {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
        [a[0] + d[0] * t, a[1] + d[1] * t]
    };
    let i = (0..r.len()).min_by(|a, b| away(foot(*a)).total_cmp(&away(foot(*b)))).unwrap_or(0);
    let (a, b) = (r[i], r[(i + 1) % r.len()]);
    let (a, b) = if away(a) <= away(b) { (a, b) } else { (b, a) };
    if near > 0.0 {
        let corner = r.iter().copied().min_by(|a, b| away(*a).total_cmp(&away(*b))).filter(|q| away(*q) <= near);
        return [corner.unwrap_or(foot(i)), b];
    }
    [a, b]
}

/// Alanları kapalı çizgi, adını yazı olarak ekler; yazı boyu alana göredir.
fn draw_shapes(out: &mut Vec<Entity>, land: &Land, shapes: &[Shape], layer: &str, name: Option<(&str, &str, usize)>) {
    let on = |mut e: Entity, layer: &str| {
        e.layer = Some(layer.trim().to_owned());
        e
    };
    for s in shapes {
        for r in &s.0 {
            let v: Vec<[f64; 4]> = land.arcs.curved(r).iter().map(|p| [p[0], p[1], 0.0, p[2]]).collect();
            out.extend(pegax_edit::path(&v, true).map(|e| on(e, layer)));
        }
    }
    if let (Some((text, layer, lines)), Some(s)) = (name, shapes.iter().max_by(|a, b| a.area().total_cmp(&b.area()))) {
        let h = height(s, lines, text);
        let c = s.label();
        out.push(on(pegax_edit::text([c[0], c[1], 0.0], h, 0.0, text, [1, 2]), layer));
    }
}
/// Alana ve ene sığan yazı boyu.
fn height(s: &Shape, lines: usize, longest: &str) -> f64 {
    let b = s.bounds();
    let wide = (b[2] - b[0]) / (0.8 * longest.chars().count().max(1) as f64);
    (s.area().sqrt() / (8.0 + 2.0 * lines as f64)).min(wide).clamp(0.3, 5.0)
}

fn list(parcels: &[Parcel], s: &Settings) -> Value {
    let (known, bad) = titles(&s.titles);
    let rows: Vec<Value> = parcels
        .iter()
        .take(ROWS)
        .map(|p| {
            // yanılma sınırı tapu alanı için: iç ve dış sınır
            let range = if s.accuracy == 0.0 {
                let l = limits::archive(p.area);
                [p.area - l, p.area + l]
            } else {
                let r: Vec<[f64; 2]> = p.shape.0.iter().map(|r| limits::provisional(r, s.accuracy)).collect();
                let o = p.area - p.shape.area();
                // adanın büyüğü parselin küçüğüdür
                [o + r[0][0] - r[1..].iter().map(|h| h[1]).sum::<f64>(), o + r[0][1] - r[1..].iter().map(|h| h[0]).sum::<f64>()]
            };
            let title = known.get(&p.name).map(|t| t.area);
            // tapu alanı 0,01 m²'ye yuvarlıdır
            let ok = title.map(|t| t >= range[0] - 0.005 && t <= range[1] + 0.005);
            json!({ "name": p.name, "named": p.named, "area": p.area, "round": round(&p.shape), "title": title, "range": range, "ok": ok, "at": p.shape.label() })
        })
        .collect();
    let names: HashSet<&str> = parcels.iter().map(|p| &p.name[..]).collect();
    let mut unknown: Vec<&String> = known.keys().filter(|n| !names.contains(&n[..])).collect();
    unknown.sort();
    json!({ "rows": rows, "count": parcels.len(), "area": parcels.iter().map(|p| p.area).sum::<f64>(), "bad": bad, "unknown": unknown })
}

/// Çevre, adalar dahil; yay kirişlerle.
fn round(s: &Shape) -> f64 {
    s.0.iter().flat_map(|r| r.iter().zip(r.iter().cycle().skip(1))).map(|(a, b)| hypot(b[0] - a[0], b[1] - a[1])).sum()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Flaw {
    /// komşuların arasında kalan boşluk; değilse bindirme
    gap: bool,
    area: f64,
    at: P2,
    names: Vec<String>,
    rings: Vec<Vec<P2>>,
}

/// Noktanın halkanın kenarlarına uzaklığı.
fn to_ring(r: &[P2], p: P2) -> f64 {
    let ends = r.iter().zip(r.iter().cycle().skip(1));
    ends.map(|(a, b)| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let l = d[0] * d[0] + d[1] * d[1];
        let t = if l > 0.0 { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
        hypot(a[0] + t * d[0] - p[0], a[1] + t * d[1] - p[1])
    })
    .fold(f64::INFINITY, f64::min)
}

/// Dış sınıra yalnız bir köşede değen boşluklar: sınır o köşeden iki kez geçer, aradaki halka ters yönlüdür.
fn pockets(r: &[P2]) -> Vec<Vec<P2>> {
    let bits = |p: &P2| [p[0].to_bits(), p[1].to_bits()];
    let turn = polygon_area(r) > 0.0;
    let mut out = vec![];
    let mut path: Vec<P2> = vec![];
    let mut at: HashMap<[u64; 2], usize> = HashMap::new();
    for p in r {
        if let Some(k) = at.get(&bits(p)).copied() {
            let ring: Vec<P2> = path.drain(k..).collect();
            for q in &ring {
                at.remove(&bits(q));
            }
            if (polygon_area(&ring) > 0.0) != turn {
                out.push(ring);
            }
        }
        at.insert(bits(p), path.len());
        path.push(*p);
    }
    out
}

/// Parsellerin topolojisi: ikisinin de saydığı alan ve hiçbirinin saymadığı, çevresi kapalı alan. Alanın eşdeğer kalınlığı
/// (2·alan / çevre) çizim toleransını aşmıyorsa sayı yuvarlamasıdır.
fn flaws(parcels: &[Parcel]) -> Vec<Flaw> {
    let thick = |s: &Shape| s.area() * 2.0 > TOL * round(s);
    let boxes: Vec<Box4> = parcels.iter().map(|p| p.shape.bounds()).collect();
    let mut out = vec![];
    let mut left = VERTICES;
    let mut keep = |gap: bool, s: &Shape, names: Vec<String>| {
        let s = std::slice::from_ref(s);
        out.push(Flaw { gap, area: total(s), at: s[0].label(), names, rings: outline(s, &mut left) });
    };
    for (a, b) in meets(&boxes, &boxes) {
        if a < b {
            let both = common(&parcels[a].shape, &parcels[b].shape);
            both.iter().filter(|s| thick(s)).for_each(|s| keep(false, s, vec![parcels[a].name.clone(), parcels[b].name.clone()]));
        }
    }
    let shapes: Vec<Shape> = parcels.iter().map(|p| p.shape.clone()).collect();
    let united = overlay(&shapes, &[], Op::Union);
    let holes = united.iter().flat_map(|s| s.0[1..].iter().cloned().chain(pockets(&s.0[0])));
    for hole in holes {
        let Some(s) = Shape::new(vec![hole]).filter(thick) else { continue };
        let b = s.bounds();
        let wide = [b[0] - TOL, b[1] - TOL, b[2] + TOL, b[3] + TOL];
        let hole = &s.0[0];
        // yalnız köşesiyle değen parsel komşu değildir: ortak kenarın iki ucu vardır
        let shares = |r: &[P2]| {
            let mut ends: Vec<P2> = hole.iter().filter(|p| to_ring(r, **p) <= TOL).copied().collect();
            for p in r.iter().filter(|p| to_ring(hole, **p) <= TOL) {
                if ends.iter().all(|q| hypot(p[0] - q[0], p[1] - q[1]) > 2.0 * TOL) {
                    ends.push(*p);
                }
            }
            ends.len() > 1
        };
        let near = parcels.iter().zip(&boxes).filter(|(p, k)| !apart(k, &wide) && p.shape.0.iter().any(|r| shares(r)));
        let names = near.map(|(p, _)| p.name.clone()).collect();
        keep(true, &s, names);
    }
    out.sort_by(|a, b| b.area.total_cmp(&a.area));
    out.truncate(ROWS);
    out
}

fn arranged(land: &mut Land, parcels: &[Parcel], s: &Settings, draw: Option<&str>) -> Result<(Value, Vec<Entity>), TaskError> {
    let plots = land.parcels(&s.plots, &s.plot_names, false)?;
    let mut public: Vec<Shape> = s.public.iter().filter(|l| !l.trim().is_empty()).flat_map(|l| land.closed(l)).map(|c| c.1).collect();
    knit_few(&mut public);
    let public = overlay(&public, &[], Op::Union);
    let of = |p: &[Parcel]| p.iter().map(|p| p.shape.clone()).collect::<Vec<_>>();
    let site = if s.site.trim().is_empty() {
        let all: Vec<Shape> = of(parcels).into_iter().chain(of(&plots)).chain(public.iter().cloned()).collect();
        overlay(&all, &[], Op::Union)
    } else {
        land.union(&s.site)
    };
    if site.is_empty() {
        return Err(TaskError::new("cad_empty", s.site.trim()));
    }
    let (known, mut bad) = titles(&s.titles);
    let public = overlay(&public, &site, Op::Both);
    // giren kısım: tapu alanı, düzenleme sınırının içinde kalan oranıyla
    let mut entering = vec![];
    for p in parcels {
        let part = overlay(std::slice::from_ref(&p.shape), &site, Op::Both);
        let inside = total(&part);
        if inside <= SLIVER {
            continue;
        }
        let whole = p.shape.area();
        let share = if whole - inside <= SLIVER { 1.0 } else { inside / whole };
        let t = known.get(&p.name).copied().unwrap_or(Title { area: p.area, ..Default::default() });
        let open = if share == 1.0 {
            total(&overlay(std::slice::from_ref(&p.shape), &public, Op::Both))
        } else {
            total(&overlay(&part, &public, Op::Both))
        };
        let e = Entry { area: t.area * share, ceded: t.ceded * share, exempt: t.exempt, public: open };
        entering.push((p, e, inside));
    }
    if entering.is_empty() {
        return Err(TaskError::new("cad_outside", ""));
    }
    let entries: Vec<Entry> = entering.iter().map(|e| e.1).collect();
    let (registered, computed) = (entries.iter().map(|e| e.area).sum::<f64>(), entering.iter().map(|e| e.2).sum::<f64>());
    // tescil dışı alan (kadastro yolu vb.) kapanan ya da yol kalan kısmıyla umumi alana katılır (md. 14/4)
    let free = (total(&site) - computed).max(0.0);
    let plotted: f64 = plots.iter().map(|p| p.area).sum();
    // çizimle tapu arasındaki fark dağıtımı bozmasın: pay, tapu alanından imar parselleri düşülerek bulunur
    let need = registered - plotted;
    let c = arrange::contribution(&entries, need, s.limit / 100.0);
    let index = |list: &mut dyn Iterator<Item = &Parcel>| list.enumerate().map(|(i, p)| (p.name.clone(), i)).collect::<HashMap<_, _>>();
    let (from, to) = (index(&mut entering.iter().map(|e| e.0)), index(&mut plots.iter()));
    let (mut fixed, mut bad_lots) = (vec![], vec![]);
    for (i, l) in s.lots.lines().enumerate() {
        match words(l)[..] {
            [] => {}
            [a, b, m] => match (from.get(a), to.get(b), number(m)) {
                (Some(&from), Some(&to), Some(m)) => fixed.push(Lot { from, to, area: (m * 100.0).round() as i64 }),
                _ => bad_lots.push(i + 1),
            },
            _ => bad_lots.push(i + 1),
        }
    }
    // yerinden tahsis: örtüşen alan yer değiştirmez, örtüşmeyen merkezler arası uzaklık kadar değiştirir
    let boxes = |l: &mut dyn Iterator<Item = &Parcel>| l.map(|p| p.shape.bounds()).collect::<Vec<_>>();
    let mut over: HashMap<(usize, usize), f64> = HashMap::new();
    for (i, j) in meets(&boxes(&mut entering.iter().map(|e| e.0)), &boxes(&mut plots.iter())) {
        let a = total(&common(&entering[i].0.shape, &plots[j].shape));
        if a > SLIVER {
            over.insert((i, j), a / entering[i].2.min(plots[j].area));
        }
    }
    let centers = |l: &mut dyn Iterator<Item = &Parcel>| l.map(|p| p.shape.centroid()).collect::<Vec<_>>();
    let (ca, cb) = (centers(&mut entering.iter().map(|e| e.0)), centers(&mut plots.iter()));
    let cost = |i: usize, j: usize| {
        let d = hypot(ca[i][0] - cb[j][0], ca[i][1] - cb[j][1]);
        d * (1.0 - over.get(&(i, j)).copied().unwrap_or(0.0).min(1.0))
    };
    let areas: Vec<f64> = plots.iter().map(|p| p.area).collect();
    let lots = arrange::distribute(&c.left, &areas, cost, &fixed).map_err(|f| match f {
        arrange::Fault::TooLarge => TaskError::new("cad_large", arrange::MAX),
        arrange::Fault::Empty => TaskError::new("cad_empty", s.plots.trim()),
        arrange::Fault::From(i) => TaskError::new("cad_over", &entering[i].0.name),
        arrange::Fault::To(i) => TaskError::new("cad_over", &plots[i].name),
    })?;
    let mut new = vec![];
    if let Some(layer) = draw {
        for (j, p) in plots.iter().enumerate() {
            let mine: Vec<&Lot> = lots.iter().filter(|l| l.to == j).collect();
            let words: Vec<String> = mine.iter().map(|l| format!("{} {:.2}", entering[l.from].0.name, l.area as f64 / 100.0)).collect();
            let longest = words.iter().max_by_key(|w| w.chars().count()).map_or("", |w| w);
            let h = height(&p.shape, mine.len(), longest);
            let at = p.shape.label();
            for (k, w) in words.iter().enumerate() {
                // imar parselinin kendi numarasının altına
                let y = at[1] - h * 1.6 * (k as f64 + 1.2);
                let mut e = pegax_edit::text([at[0], y, 0.0], h * 0.8, 0.0, w, [1, 2]);
                e.layer = Some(layer.trim().to_owned());
                new.push(e);
            }
        }
    }
    bad.sort_unstable();
    let parcels: Vec<Value> = entering
        .iter()
        .enumerate()
        .map(|(i, (p, e, inside))| {
            json!({ "name": p.name, "area": e.area, "computed": inside, "ceded": e.ceded, "exempt": e.exempt, "public": e.public, "cut": c.cut[i], "taken": c.taken[i], "left": c.left[i], "at": p.shape.label() })
        })
        .collect();
    let answer = json!({
        "site": total(&site), "registered": registered, "computed": computed, "public": total(&public), "free": free, "plotted": plotted,
        "need": need, "rate": c.rate, "wanted": c.wanted, "missing": c.missing, "surplus": c.surplus,
        // düzenleme sınırı = umumi alan + imar parselleri olmalı
        "gap": total(&site) - total(&public) - plotted,
        "parcels": parcels,
        "plots": plots.iter().map(|p| json!({ "name": p.name, "area": p.area, "at": p.shape.label() })).collect::<Vec<_>>(),
        "lots": lots.iter().map(|l| [l.from as i64, l.to as i64, l.area]).collect::<Vec<_>>(),
        "bad": bad, "badLots": bad_lots,
    });
    Ok((value(answer)?, new))
}
fn knit_few(s: &mut [Shape]) {
    if s.len() < 2000 {
        knit(s, TOL);
    }
}
