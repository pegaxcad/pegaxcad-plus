//! Yazı, ölçü, etiket ve blok istekleri (`cmd: "note"`, işin adı `op`).

use crate::block::{attribute_text, Seat};
use crate::note::{self, corner, At, Data, Note, Shape, Sign, Tables, Tie};
use crate::prims::{dist, El, P2};
use crate::request::text;
use crate::tie::locate;
use crate::wording::Search;
use crate::{finite, BlockDef, Editor, Fault, Track};
use pegax_geom::math::{atan2, cos, sin, to_degrees, to_radians};
use pegax_model::{Entity, Kind};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Ölçünün türü; `Auto` gösterilen nesneden ve yerden bulunur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DimKind {
    Auto,
    Horizontal,
    Vertical,
    Aligned,
    Rotated,
    Angle,
    ArcLength,
    Radius,
    Diameter,
    Ordinate,
    /// öncekiyle aynı baştan
    Baseline,
    /// öncekinin bittiği yerden
    Chain,
}
/// Gösterilen yer; `id` varsa nesnenin kendisi.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Pick {
    pub p: P2,
    #[serde(default)]
    pub id: Option<u32>,
}
/// Yerleştirilen bloğun yeri.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Spot {
    pub p: P2,
    #[serde(default = "one")]
    pub scale: P2,
    #[serde(default)]
    pub rot: f64,
}
fn one() -> P2 {
    [1.0; 2]
}
#[derive(Clone, Debug, Deserialize)]
pub struct CodeRule {
    pub code: String,
    pub block: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "op", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    Dim {
        kind: DimKind,
        picks: Vec<Pick>,
        place: P2,
        #[serde(default)]
        angle: f64,
        #[serde(default)]
        style: String,
        #[serde(default)]
        text: Option<String>,
        /// zincir ve taban çizgisinin önceki ölçüsü
        #[serde(default)]
        base: Option<u32>,
        layer: Option<String>,
    },
    /// kapalı ya da açık çizgilerin bütün kenarlarına hizalı ölçü
    DimEdges {
        ids: Vec<u32>,
        distance: f64,
        style: String,
        layer: Option<String>,
    },
    Leader {
        points: Vec<P2>,
        text: String,
        block: Option<String>,
        style: String,
        height: Option<f64>,
        layer: Option<String>,
    },
    /// işaret çizgisine kol ekler; `remove`: kolu siler
    Leg {
        id: u32,
        to: P2,
        remove: Option<usize>,
    },
    Symbol {
        sign: Sign,
        points: Vec<P2>,
        #[serde(default)]
        angle: f64,
        height: f64,
        style: String,
        layer: Option<String>,
    },
    Table {
        p: P2,
        cells: Vec<Vec<String>>,
        height: f64,
        #[serde(default)]
        angle: f64,
        data: Option<Data>,
        #[serde(default)]
        uses: Vec<u32>,
        layer: Option<String>,
    },
    /// alanlı ya da düz tek satır yazı
    Line {
        p: P2,
        height: f64,
        rot: f64,
        text: String,
        align: [i32; 2],
        style: Option<String>,
        layer: Option<String>,
    },
    /// çok satırlı yazı; `id` verilirse o nesne değişir
    Para {
        p: P2,
        text: String,
        height: f64,
        width: f64,
        #[serde(default)]
        rot: f64,
        attach: i32,
        #[serde(default)]
        spacing: Option<f64>,
        /// sütun sayısı ve arası
        #[serde(default)]
        columns: Option<P2>,
        style: Option<String>,
        layer: Option<String>,
        id: Option<u32>,
    },
    /// notun kendisi: düzenleyici için
    Of {
        id: u32,
    },
    /// notun verilen alanları değişir
    Edit {
        id: u32,
        shape: Option<Shape>,
        points: Option<Vec<P2>>,
        style: Option<String>,
        text: Option<String>,
        height: Option<f64>,
    },
    /// kopmuş bağları, noktaların durduğu yerdeki nesnelere yeniden kurar
    Reconnect {
        ids: Vec<u32>,
    },
    /// bağı kopmuş notlar
    Broken,
    Tables,
    SetTables {
        tables: Tables,
    },
    /// çizimin ölçeği, 1:N
    Scale {
        to: f64,
    },
    /// yazı ve bloğun boyunu kâğıda (mm) bağlar ya da çözer
    Paper {
        ids: Vec<u32>,
        #[serde(default)]
        mm: Option<f64>,
        on: bool,
    },
    LabelAll {
        style: String,
        #[serde(default)]
        ids: Vec<u32>,
        #[serde(default)]
        visible: Vec<bool>,
    },
    Declutter {
        #[serde(default)]
        ids: Vec<u32>,
    },
    Find {
        search: Search,
    },
    Replace {
        search: Search,
        to: String,
    },
    /// blok kütüphanesi
    Blocks {
        #[serde(default)]
        lines: bool,
    },
    BlockFields {
        name: String,
    },
    Define {
        name: String,
        base: P2,
        ids: Vec<u32>,
        convert: bool,
        layer: Option<String>,
    },
    Attribute {
        p: P2,
        height: f64,
        #[serde(default)]
        rot: f64,
        tag: String,
        prompt: String,
        default: String,
        #[serde(default)]
        hidden: bool,
        layer: Option<String>,
    },
    Place {
        name: String,
        seats: Vec<Spot>,
        layer: Option<String>,
        #[serde(default)]
        values: BTreeMap<String, String>,
        /// çizimde olmayan tanımlar ve katmanlarının rengi
        #[serde(default)]
        defs: Vec<BlockDef>,
        #[serde(default)]
        layers: Vec<(String, u32)>,
        #[serde(default)]
        relative: bool,
        /// yerleştirildiği yerdeki nesneye bağlanır
        #[serde(default)]
        tie: bool,
    },
    /// koda göre noktalara sembol
    Codes {
        rules: Vec<CodeRule>,
        scale: f64,
        #[serde(default)]
        ids: Vec<u32>,
        layer: Option<String>,
        #[serde(default)]
        defs: Vec<BlockDef>,
    },
    /// kodlar ve nokta sayıları
    CodeList,
    /// bloğu nesneye bağlar
    Pin {
        id: u32,
        to: P2,
    },
    /// alanı ve bağı düz nesneye çevirir
    Unpin {
        ids: Vec<u32>,
    },
    Purge {
        names: Vec<String>,
    },
    Open {
        id: u32,
    },
    Close {
        save: bool,
    },
    AttributeTable {
        name: String,
    },
    /// özniteliklerin değerleri; yerleşimin kendisi ya da özniteliği
    SetAttributes {
        id: u32,
        values: BTreeMap<String, String>,
    },
}

/// Bir işin sonucu: eklenenler, rapor, geçmişteki adı. Adı olmayan iş yalnız okur.
pub(crate) type Made = (Vec<u32>, Value, Option<&'static str>);

fn on(layer: Option<String>) -> Entity {
    let mut e = Entity::new(Kind::Insert, vec![0.0; 9], vec![1, 1]);
    e.layer = layer;
    e
}
fn has_field(s: &str) -> bool {
    s.split_once('{').is_some_and(|(_, r)| r.contains('}'))
}
fn angle_of(c: P2, p: P2) -> f64 {
    to_degrees(atan2(p[1] - c[1], p[0] - c[0])).rem_euclid(360.0)
}

impl Editor {
    /// Bağlanmış notlar: noktalar değiştirilmeden, durdukları yerdeki nesneye.
    fn tied(&mut self, mut n: Note, from: usize) -> Note {
        n.ties = (0..n.points.len()).map(|k| if k >= from { None } else { self.tie_at(n.points[k]) }).collect();
        n
    }
    /// Gösterilenlerden ölçü.
    fn dimension(&mut self, kind: DimKind, picks: &[Pick], place: P2, angle: f64, base: Option<u32>) -> Result<Note, Fault> {
        use DimKind::*;
        finite(&[place[0], place[1], angle])?;
        picks.iter().try_for_each(|p| finite(&p.p))?;
        let mut kind = kind;
        // öncekine eklenen
        if matches!(kind, Baseline | Chain) {
            let old = base.and_then(|b| self.note(b)).cloned().ok_or(Fault::Nothing)?;
            if !matches!(old.shape, Shape::Linear { .. } | Shape::Aligned) {
                return Err(Fault::Unsupported);
            }
            let p = picks.first().ok_or(Fault::Nothing)?.p;
            let deg = if let Shape::Linear { angle } = old.shape { angle } else { angle_of(old.points[0], old.points[1]) };
            let d = [cos(to_radians(deg)), sin(to_radians(deg))];
            let normal = [-d[1], d[0]];
            // zincirde yeni noktaya yakın uçtan
            let along = |q: P2| (q[0] - old.points[0][0]) * d[0] + (q[1] - old.points[0][1]) * d[1];
            let (from, mut line) = match kind {
                Chain => (
                    if along(p) >= along(old.points[0]).min(along(old.points[1])) && along(old.points[0]) < along(old.points[1])
                        || along(p) < along(old.points[0]).min(along(old.points[1])) && along(old.points[0]) > along(old.points[1])
                    {
                        1
                    } else {
                        0
                    },
                    old.points[2],
                ),
                _ => (0, old.points[2]),
            };
            if kind == Baseline {
                // ölçü çizgisi dışarı doğru bir satır kayar
                let s = self.dim_style(&old.style);
                let side = (old.points[2][0] - old.points[0][0]) * normal[0] + (old.points[2][1] - old.points[0][1]) * normal[1];
                let k = s.mm(s.height * 2.0 + s.gap) * if side < 0.0 { -1.0 } else { 1.0 };
                line = [line[0] + normal[0] * k, line[1] + normal[1] * k];
            }
            let mut n = Note::new(Shape::Linear { angle: deg.rem_euclid(180.0) }, vec![old.points[from], p, line]);
            n.ties = vec![old.ties.get(from).copied().flatten(), self.tie_at(p), None];
            return Ok(n);
        }
        let shown: Vec<(Entity, Track, u32, P2)> = picks
            .iter()
            .filter_map(|p| {
                let e = self.entity(p.id?).ok()?;
                let t = crate::ops::to_track(&e)?;
                Some((e, t, p.id?, p.p))
            })
            .collect();
        let picked = |t: &Track, p: P2| (t.nearest(p).0 as usize).min(t.els.len() - 1);
        let ends = |t: &Track, k: usize| (At::Vertex(k), At::Vertex((k + 1) % (t.els.len() + !t.closed as usize)));
        if let [(ea, a, ia, pa), (eb, b, ib, pb)] = &shown[..] {
            let (i, j) = (picked(a, *pa), picked(b, *pb));
            let (El::Seg(..), El::Seg(..)) = (a.els[i], b.els[j]) else { return Err(Fault::Unsupported) };
            let ties = [(ia, ends(a, i)), (ib, ends(b, j))].map(|(s, (x, y))| [x, y].map(|at| Tie { source: *s, at }));
            let of = |e: &Entity, t: &Tie| locate(e, t.at, None, [0.0; 2]).map(|p| [p.0[0], p.0[1]]).ok_or(Fault::Unsupported);
            let mut points = vec![of(ea, &ties[0][0])?, of(ea, &ties[0][1])?, of(eb, &ties[1][0])?, of(eb, &ties[1][1])?, place];
            let mut all: Vec<Option<Tie>> = ties.as_flattened().iter().copied().map(Some).chain([None]).collect();
            if corner(&points).is_none() {
                // koşut doğrular: aralarındaki dik uzaklık
                let El::Seg(p, q) = a.els[i] else { return Err(Fault::Unsupported) };
                let u = b.els[j].nearest(*pa);
                let deg = angle_of(p, q) + 90.0;
                points = vec![points[0], b.els[j].at(u), place];
                all = vec![all[0], Some(Tie { source: *ib, at: At::On(j as f64 + u) }), None];
                return Ok(Note { ties: all, ..Note::new(Shape::Linear { angle: deg.rem_euclid(180.0) }, points) });
            }
            return Ok(Note { ties: all, ..Note::new(Shape::Angle, points) });
        }
        if let [(e, t, id, p)] = &shown[..] {
            let k = picked(t, *p);
            let tie = |at| Some(Tie { source: *id, at });
            if let El::Arc(a) = &t.els[k] {
                if kind == Auto {
                    kind = if a.full() { Diameter } else { Radius };
                }
                let whole = matches!(e.kind, Kind::Circle | Kind::Arc);
                let edge = a.at(0.5);
                if kind == ArcLength {
                    if a.full() {
                        return Err(Fault::Unsupported);
                    }
                    let (mut from, mut to) = (a.at(0.0), a.at(1.0));
                    let (mut x, mut y) = if whole { (At::Vertex(0), At::Vertex(1)) } else { ends(t, k) };
                    if a.sweep < 0.0 {
                        (from, to, x, y) = (to, from, y, x);
                    }
                    let center = if whole { tie(At::Center) } else { None };
                    return Ok(Note {
                        ties: vec![center, tie(x), tie(y), None],
                        ..Note::new(Shape::ArcLength, vec![a.c, from, to, place])
                    });
                }
                if matches!(kind, Radius | Diameter) {
                    let shape = if kind == Radius { Shape::Radius } else { Shape::Diameter };
                    let center = if whole { tie(At::Center) } else { None };
                    let on = if whole { tie(At::Angle(angle_of(a.c, edge))) } else { tie(At::Mid(k)) };
                    return Ok(Note { ties: vec![center, on, None], ..Note::new(shape, vec![a.c, edge, place]) });
                }
                return Err(Fault::Unsupported);
            }
            if !matches!(kind, Ordinate) {
                let (x, y) = ends(t, k);
                let points = vec![t.els[k].at(0.0), t.els[k].at(1.0), place];
                let shape = self.straight(kind, &points, angle)?;
                return Ok(Note { ties: vec![tie(x), tie(y), None], ..Note::new(shape, points) });
            }
        }
        let p: Vec<P2> = picks.iter().map(|p| p.p).collect();
        let (shape, points) = match (kind, &p[..]) {
            (Ordinate, [a, ..]) => {
                let x = (place[1] - a[1]).abs() >= (place[0] - a[0]).abs();
                (Shape::Ordinate { x }, vec![*a, place])
            }
            // köşe ve iki kolu
            (Angle | Auto, [v, a, b]) => (Shape::Angle, vec![*v, *a, *v, *b, place]),
            (_, [a, b]) => {
                let q = vec![*a, *b, place];
                (self.straight(kind, &q, angle)?, q)
            }
            _ => return Err(Fault::Unsupported),
        };
        if dist(points[0], points[1]) < 1e-9 {
            return Err(Fault::TooLarge);
        }
        let n = points.len();
        Ok(self.tied(Note::new(shape, points), n - 1))
    }
    /// İki nokta arasındaki ölçünün doğrultusu. Kendiliğinden: yer, iki noktanın kutusunun üstünde ya da altındaysa yatay, yanındaysa
    /// dikey, içindeyse hizalı.
    fn straight(&self, kind: DimKind, p: &[P2], angle: f64) -> Result<Shape, Fault> {
        let (lo, hi) = ([0, 1].map(|k| p[0][k].min(p[1][k])), [0, 1].map(|k| p[0][k].max(p[1][k])));
        let over = |k: usize| p[2][k] < lo[k] || p[2][k] > hi[k];
        let flat = [0, 1].map(|k| hi[k] - lo[k] < 1e-6 * (hi[1 - k] - lo[1 - k]).max(1e-9));
        Ok(match kind {
            DimKind::Horizontal => Shape::Linear { angle: 0.0 },
            DimKind::Vertical => Shape::Linear { angle: 90.0 },
            DimKind::Rotated => Shape::Linear { angle: angle.rem_euclid(180.0) },
            DimKind::Aligned => Shape::Aligned,
            DimKind::Auto if flat[0] || flat[1] => Shape::Aligned,
            DimKind::Auto => match (over(0), over(1)) {
                (false, true) => Shape::Linear { angle: 0.0 },
                (true, false) => Shape::Linear { angle: 90.0 },
                _ => Shape::Aligned,
            },
            _ => return Err(Fault::Unsupported),
        })
    }

    pub(crate) fn job(&mut self, j: Job) -> Result<Made, Fault> {
        let none = Value::Null;
        Ok(match j {
            Job::Dim { kind, picks, place, angle, style, text, base, layer } => {
                let mut n = self.dimension(kind, &picks, place, angle, base)?;
                (n.style, n.text) = (style, text.filter(|t| !t.is_empty()));
                let s = self.dim_style(&n.style);
                let shown = note::value(&n, &s, &self.outside).map(|v| if n.shape == Shape::Angle { s.angle(v) } else { s.length(v) });
                (self.add_notes(vec![n], &on(layer))?, json!({"value": shown}), Some("dim"))
            }
            Job::DimEdges { ids, distance, style, layer } => {
                finite(&[distance])?;
                let mut out = vec![];
                for id in ids {
                    let Some(t) = crate::ops::to_track(&self.entity(id)?) else { continue };
                    let side = if t.closed { t.area().signum() } else { -1.0 };
                    for (k, e) in t.els.iter().enumerate() {
                        let El::Seg(a, b) = e else { continue };
                        let l = dist(*a, *b);
                        if l < 1e-9 {
                            continue;
                        }
                        // dışarıda
                        let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                        let q = [m[0] + (b[1] - a[1]) / l * side * distance, m[1] - (b[0] - a[0]) / l * side * distance];
                        let mut n = Note::new(Shape::Aligned, vec![*a, *b, q]);
                        let last = (k + 1) % (t.els.len() + !t.closed as usize);
                        n.ties = vec![Some(Tie { source: id, at: At::Vertex(k) }), Some(Tie { source: id, at: At::Vertex(last) }), None];
                        n.style.clone_from(&style);
                        out.push(n);
                    }
                }
                if out.is_empty() {
                    return Err(Fault::Unsupported);
                }
                (self.add_notes(out, &on(layer))?, none, Some("dim"))
            }
            Job::Leader { points, text, block, style, height, layer } => {
                if text.trim().is_empty() && block.is_none() || block.as_ref().is_some_and(|b| self.doc.block(b).is_none()) {
                    return Err(Fault::Invalid);
                }
                let mut n = Note::new(Shape::Leader { block }, points);
                n.ties = std::iter::once(None).chain(n.points[1..].iter().map(|p| self.tie_at(*p))).collect();
                (n.text, n.style, n.height) = (Some(text), style, height);
                (self.add_notes(vec![n], &on(layer))?, none, Some("leader"))
            }
            Job::Leg { id, to, remove } => {
                let mut n = self.note(id).cloned().filter(|n| matches!(n.shape, Shape::Leader { .. })).ok_or(Fault::Unsupported)?;
                match remove {
                    Some(k) if k > 0 && k < n.points.len() && n.points.len() > 2 => {
                        n.points.remove(k);
                        n.ties.remove(k);
                        n.levels.clear();
                    }
                    Some(_) => return Err(Fault::Unsupported),
                    None => {
                        finite(&to)?;
                        n.points.push(to);
                        let t = self.tie_at(to);
                        n.ties.push(t);
                    }
                }
                n.broken = n.broken && n.ties[1..].iter().any(Option::is_none);
                let like = self.entity(id)?;
                (self.put_notes(vec![id], vec![(n, like)])?, none, Some("leader"))
            }
            Job::Symbol { sign, points, angle, height, style, layer } => {
                let mut n = Note::new(Shape::Symbol { sign, angle }, points);
                let len = n.points.len();
                n = self.tied(n, len);
                (n.style, n.height) = (style, Some(height));
                (self.add_notes(vec![n], &on(layer))?, none, Some("symbol"))
            }
            Job::Table { p, cells, height, angle, data, uses, layer } => {
                let widths = crate::tie::fit(&cells, height);
                let mut n = Note::new(Shape::Table { widths, cells, angle, data }, vec![p]);
                (n.height, n.uses) = (Some(height), uses);
                (self.add_notes(vec![n], &on(layer))?, none, Some("table"))
            }
            Job::Line { p, height, rot, text: s, align, style, layer } => {
                finite(&[p[0], p[1], height, rot])?;
                if height <= 0.0 || s.trim().is_empty() || s.chars().any(char::is_control) {
                    return Err(Fault::Invalid);
                }
                let mut e = text([p[0], p[1], 0.0], height, rot, &s, align);
                (e.layer, e.style) = (layer, style);
                self.styled(&mut e);
                if has_field(&s) {
                    let mut n = Note::new(Shape::Field { form: s }, vec![p]);
                    n = self.tied(n, 1);
                    (self.add_notes(vec![n], &e)?, none, Some("add"))
                } else {
                    (self.commit(vec![], &[e])?, none, Some("add"))
                }
            }
            Job::Para { p, text, height, width, rot, attach, spacing, columns, style, layer, id } => {
                finite(&[p[0], p[1], height, width, rot])?;
                let columns = columns.filter(|c| c[0] >= 2.0);
                let sane = height > 0.0 && width >= 0.0 && (1..=9).contains(&attach) && spacing.is_none_or(|s| (0.25..=4.0).contains(&s));
                let split = columns.is_none_or(|c| c[0] <= 20.0 && c[1] >= 0.0 && width > c[1] * (c[0] - 1.0));
                if !sane || !split || text.trim().is_empty() || text.len() > 100_000 {
                    return Err(Fault::Invalid);
                }
                let mut f = vec![p[0], p[1], 0.0, height, rot, width, spacing.unwrap_or(1.0), 0.0, 0.0];
                if let Some(c) = columns {
                    f.extend([c[0].floor(), c[1]]);
                }
                let raw = text.replace("\r\n", "\\P").replace('\n', "\\P");
                let i = vec![attach, 0, -1];
                if let Some(id) = id {
                    let kind = self.entity(id)?.kind;
                    if !matches!(kind, Kind::MText | Kind::Text) {
                        return Err(Fault::Unsupported);
                    }
                    let made = self.edit(&[id], |e| {
                        let z = e.f[2];
                        (e.kind, e.f, e.i, e.s) = (Kind::MText, f.clone(), i.clone(), vec![Some(raw.clone())]);
                        e.f[2] = z;
                        e.style.clone_from(&style);
                        if layer.is_some() {
                            e.layer.clone_from(&layer);
                        }
                        true
                    })?;
                    return Ok((made, none, Some("props")));
                }
                let mut e = Entity::new(Kind::MText, f, i);
                (e.s, e.layer, e.style) = (vec![Some(raw)], layer, style);
                (self.commit(vec![], &[e])?, none, Some("add"))
            }
            Job::Of { id } => {
                let e = self.entity(id)?;
                let n = self.note(id);
                let value = n.filter(|n| n.is_dimension()).and_then(|n| note::value(n, &self.dim_style(&n.style), &self.outside));
                let para = (e.kind == Kind::MText).then(|| {
                    json!({"raw": e.s[0], "height": e.f[3], "rot": e.f[4], "width": e.f[5], "spacing": e.f[6], "attach": e.i[0], "style": e.style,
                        "p": [e.f[0], e.f[1]], "columns": e.f.get(9).zip(e.f.get(10)).map(|(a, b)| [*a, *b])})
                });
                (vec![], json!({"note": n, "value": value, "para": para, "layer": e.layer}), None)
            }
            Job::Edit { id, shape, points, style, text, height } => {
                let mut n = self.note(id).cloned().ok_or(Fault::Nothing)?;
                if self.locked(id) {
                    return Err(Fault::Locked);
                }
                if let Some(s) = shape {
                    if std::mem::discriminant(&s) != std::mem::discriminant(&n.shape) {
                        return Err(Fault::Invalid);
                    }
                    n.shape = s;
                }
                if let Shape::Table { widths, cells, .. } = &mut n.shape {
                    let columns = cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
                    if widths.len() != columns {
                        *widths = crate::tie::fit(cells, height.or(n.height).unwrap_or(1.0));
                    }
                }
                if let Some(p) = points {
                    n.points = p;
                }
                if let Some(s) = style {
                    n.style = s;
                }
                if let Some(t) = text {
                    n.text = Some(t).filter(|t| !t.is_empty());
                }
                n.height = height.or(n.height);
                let like = self.entity(id)?;
                (self.put_notes(vec![id], vec![(n, like)])?, none, Some("props"))
            }
            Job::Reconnect { ids } => {
                let mut list = vec![];
                for id in ids {
                    let Some(mut n) = self.note(id).cloned() else { continue };
                    let free = match n.shape {
                        Shape::Leader { .. } => 0..1,
                        _ if n.is_dimension() => n.points.len() - 1..n.points.len(),
                        _ => 0..0,
                    };
                    n.ties.resize(n.points.len(), None);
                    for k in (0..n.points.len()).filter(|k| !free.contains(k)) {
                        if n.ties[k].is_none() {
                            n.ties[k] = self.tie_at(n.points[k]);
                        }
                    }
                    n.broken = (0..n.points.len()).any(|k| !free.contains(&k) && n.ties[k].is_none());
                    list.push((id, n));
                }
                let (ids, notes): (Vec<u32>, Vec<Note>) = list.into_iter().unzip();
                if ids.is_empty() {
                    return Err(Fault::Nothing);
                }
                let likes = ids.iter().map(|i| self.entity(*i)).collect::<Result<Vec<_>, _>>()?;
                let left = notes.iter().filter(|n| n.broken).count();
                (self.put_notes(ids, notes.into_iter().zip(likes).collect())?, json!({"broken": left}), Some("props"))
            }
            Job::Broken => {
                let list: Vec<Value> =
                    self.notes().into_iter().filter(|n| n.1.broken).map(|(i, n)| json!({"id": i, "p": n.points[0]})).collect();
                (vec![], json!(list), None)
            }
            Job::Tables => (vec![], json!(self.tables()), None),
            Job::SetTables { tables } => {
                let n = self.set_tables(tables)?;
                (vec![], json!({"count": n}), Some("styles"))
            }
            Job::Scale { to } => {
                let n = self.set_scale(to)?;
                (vec![], json!({"count": n}), Some("styles"))
            }
            Job::Paper { ids, mm, on } => (self.set_paper(&ids, mm, on)?, none, Some("props")),
            Job::LabelAll { style, ids, visible } => {
                let made = self.label_all(&style, &ids, &visible)?;
                let n = made.len();
                (made, json!({"count": n}), Some("label"))
            }
            Job::Declutter { ids } => {
                let before = self.revision();
                let (made, r) = self.declutter(&ids)?;
                (made, json!(r), (self.revision() != before).then_some("declutter"))
            }
            Job::Find { search } => (vec![], json!(self.find_text(&search)), None),
            Job::Replace { search, to } => {
                let (made, count, skipped) = self.replace_text(&search, &to)?;
                (made, json!({"count": count, "skipped": skipped}), Some("replace"))
            }
            Job::Blocks { lines } => {
                let mut list = self.blocks();
                if lines {
                    list.iter_mut().for_each(|b| b.lines = self.block_lines(&b.name));
                }
                (vec![], json!(list), None)
            }
            Job::BlockFields { name } => {
                let row = |(tag, prompt, default, hidden)| json!({"tag": tag, "prompt": prompt, "default": default, "hidden": hidden});
                (vec![], json!(self.block_fields(&name).into_iter().map(row).collect::<Vec<_>>()), None)
            }
            Job::Define { name, base, ids, convert, layer } => {
                (self.define_block(&name, base, &ids, convert, layer.as_deref())?, none, Some("block"))
            }
            Job::Attribute { p, height, rot, tag, prompt, default, hidden, layer } => {
                finite(&[p[0], p[1], height, rot])?;
                let mut e = text([p[0], p[1], 0.0], height, rot, "", [0, 0]);
                e.layer = layer;
                let e = attribute_text(e, &tag, &prompt, &default, hidden).filter(|_| height > 0.0).ok_or(Fault::Invalid)?;
                (self.commit(vec![], &[e])?, none, Some("add"))
            }
            Job::Place { name, seats, layer, values, defs, layers, relative, tie } => {
                let seats: Vec<Seat> = seats.into_iter().map(|s| Seat { p: s.p, scale: s.scale, rot: s.rot }).collect();
                let values = values.into_iter().map(|(k, v)| (crate::fold(&k), v)).collect();
                let layers: Vec<(&str, u32)> = layers.iter().map(|(n, c)| (&n[..], *c)).collect();
                let ties: Vec<Option<Tie>> = if tie { seats.iter().map(|s| self.tie_at(s.p)).collect() } else { vec![] };
                let made = self.place_block(&name, &seats, layer.as_deref(), &values, defs, &layers, relative)?;
                let heads = made.iter().copied().filter(|i| self.doc.entities.get(*i as usize).kind() == Kind::Insert);
                let pins: Vec<(u32, Note)> = heads
                    .zip(ties.into_iter().zip(&seats))
                    .filter_map(|(id, (t, s))| {
                        let t = t?;
                        Some((id, Note { ties: vec![Some(t)], ..Note::new(Shape::Pin { d: [0.0; 2] }, vec![s.p]) }))
                    })
                    .collect();
                self.notes.extend(pins);
                (made, none, Some("insert"))
            }
            Job::Codes { rules, scale, ids, layer, defs } => {
                finite(&[scale])?;
                if scale <= 0.0 {
                    return Err(Fault::Invalid);
                }
                let ids = if ids.is_empty() { self.on_layers(&[]) } else { ids };
                // o noktada sembolü olan atlanır
                let have: BTreeSet<u32> = self
                    .notes()
                    .values()
                    .filter(|n| matches!(n.shape, Shape::Pin { .. }))
                    .flat_map(|n| n.sources().collect::<Vec<_>>())
                    .collect();
                let mut by: BTreeMap<String, Vec<(u32, P2)>> = BTreeMap::new();
                let mut left = 0;
                for id in ids.into_iter().filter(|i| self.alive(*i) && !have.contains(i)) {
                    let e = self.doc.entities.get(id as usize);
                    if e.kind() != Kind::Point {
                        continue;
                    }
                    let code = crate::fold(e.str(1).unwrap_or("").trim());
                    // "AGAC 0.40" ve "AGAC3" de ağaçtır
                    let bare = code
                        .split(|c: char| c.is_whitespace() || c == '.' || c == '-')
                        .next()
                        .unwrap_or("")
                        .trim_end_matches(|c: char| c.is_ascii_digit());
                    let rule = rules
                        .iter()
                        .find(|r| crate::fold(&r.code) == code)
                        .or_else(|| rules.iter().find(|r| !bare.is_empty() && crate::fold(&r.code) == bare));
                    match rule {
                        Some(r) => by.entry(r.block.clone()).or_default().push((id, [e.f()[0], e.f()[1]])),
                        None => left += !code.is_empty() as usize,
                    }
                }
                if by.is_empty() {
                    return Err(Fault::Nothing);
                }
                let from = self.revision();
                let mut made = vec![];
                for (block, list) in by {
                    let seats: Vec<Seat> = list.iter().map(|(_, p)| Seat { p: *p, scale: [scale; 2], rot: 0.0 }).collect();
                    let new = self.place_block(&block, &seats, layer.as_deref(), &BTreeMap::new(), defs.clone(), &[], false)?;
                    let heads: Vec<u32> =
                        new.iter().copied().filter(|i| self.doc.entities.get(*i as usize).kind() == Kind::Insert).collect();
                    for (head, (id, p)) in heads.into_iter().zip(&list) {
                        let ties = vec![Some(Tie { source: *id, at: At::Insert })];
                        self.notes.insert(head, Note { ties, ..Note::new(Shape::Pin { d: [0.0; 2] }, vec![*p]) });
                    }
                    made.extend(new);
                }
                self.merge(from, Default::default());
                let n = made.iter().filter(|i| self.notes.contains_key(i)).count();
                (made, json!({"count": n, "left": left}), Some("symbol"))
            }
            Job::CodeList => {
                let mut n: BTreeMap<String, usize> = BTreeMap::new();
                for e in self.doc.entities.iter().filter(|e| e.kind() == Kind::Point && !e.is_hidden() && !e.is_paper()) {
                    if let Some(c) = e.str(1).map(str::trim).filter(|c| !c.is_empty()) {
                        *n.entry(c.to_owned()).or_default() += 1;
                    }
                }
                (vec![], json!(n), None)
            }
            Job::Pin { id, to } => {
                finite(&to)?;
                let e = self.entity(id)?;
                if e.kind != Kind::Insert || self.notes.get(&id).is_some_and(Note::owns_block) {
                    return Err(Fault::Unsupported);
                }
                let tie = self.tie_at(to).filter(|t| t.source != id).ok_or(Fault::NotTouching)?;
                let made = self.edit(&[id], |_| true)?;
                let n = Note { ties: vec![Some(tie)], ..Note::new(Shape::Pin { d: [e.f[0] - to[0], e.f[1] - to[1]] }, vec![to]) };
                self.notes.insert(made[0], n);
                (made, none, Some("props"))
            }
            Job::Unpin { ids } => {
                let ids: Vec<u32> = ids.into_iter().filter(|i| self.note(*i).is_some() || self.links.contains_key(i)).collect();
                let mut kept = vec![];
                for id in &ids {
                    kept.push((*id, self.notes.remove(id), self.links.remove(id)));
                }
                let made = self.edit(&ids, |_| true);
                for (id, n, l) in kept {
                    n.into_iter().for_each(|n| drop(self.notes.insert(id, n)));
                    l.into_iter().for_each(|l| drop(self.links.insert(id, l)));
                }
                (made?, none, Some("props"))
            }
            Job::Purge { names } => {
                let n = self.purge_blocks(&names)?;
                (vec![], json!({"count": n}), Some("purge"))
            }
            Job::Open { id } => (self.open_block(id)?, none, Some("blockEdit")),
            Job::Close { save } => {
                let made = self.close_block(save)?;
                (made, none, save.then_some("blockEdit"))
            }
            Job::AttributeTable { name } => {
                let (tags, rows) = self.attribute_table(&name);
                let rows: Vec<Value> = rows.into_iter().map(|(id, p, v)| json!({"id": id, "p": p, "values": v})).collect();
                (vec![], json!({"tags": tags, "rows": rows}), None)
            }
            Job::SetAttributes { id, values } => {
                let list = self.attributes(self.group(&[id]).first().copied().unwrap_or(id));
                let ids: Vec<u32> = list.iter().map(|a| a.0).collect();
                let of = |t: &str| values.iter().find(|v| crate::fold(v.0) == crate::fold(t)).map(|v| v.1.clone());
                let made = self.edit(&ids, |e| match of(e.tag.as_deref().unwrap_or("")) {
                    Some(v) if e.s.first() != Some(&Some(v.clone())) => {
                        e.s = vec![Some(v)];
                        true
                    }
                    _ => false,
                })?;
                (made, none, Some("props"))
            }
        })
    }
    /// Yazı stili yeni yazıya geçer.
    fn styled(&self, e: &mut Entity) {
        styled(&self.tables, e);
    }
}

/// Stilin sabit yüksekliği, eni ve eğikliği; paragrafın yalnız yüksekliği.
pub(crate) fn styled(t: &crate::Tables, e: &mut Entity) {
    let Some(s) = e.style.as_ref().and_then(|n| t.texts.iter().find(|s| s.name == *n)) else { return };
    if s.height > 0.0 {
        e.f[3] = s.height;
    }
    if e.kind == Kind::Text {
        if s.width > 0.0 {
            e.f[5] = s.width;
        }
        e.f[6] = s.oblique;
    }
}
