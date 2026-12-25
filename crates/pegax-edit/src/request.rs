//! Arayüzün istekleri: JSON'dan gelir, JSON döner. Masaüstü kabuğu ve arayüz testi aynı yoldan geçer.

use crate::prims::{self, dist, El, Prim, P2, P3};
use crate::shown::Hidden;
use crate::track::{polyline3, Track};
use crate::{finite, ops, Editor, Fault, LayerStyle};
use pegax_geom::math::{atan2, hypot, to_degrees};
use pegax_geom::Affine;
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Çizilecek nesne.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Shape {
    /// köşeler: x, y, kot, kabarıklık. İki köşe çizgi olur; kotları farklıysa 3B çoklu çizgi
    Path {
        points: Vec<[f64; 4]>,
        #[serde(default)]
        closed: bool,
    },
    Circle {
        c: P2,
        r: f64,
        #[serde(default)]
        z: f64,
    },
    /// üç noktadan yay
    Arc {
        a: P2,
        b: P2,
        c: P2,
        #[serde(default)]
        z: f64,
    },
    Point {
        p: P3,
        #[serde(default)]
        name: String,
        #[serde(default)]
        code: String,
    },
    Text {
        p: P3,
        height: f64,
        #[serde(default)]
        rot: f64,
        text: String,
        /// 0 sol, 1 orta, 2 sağ; 0 taban, 2 orta, 3 üst
        #[serde(default)]
        align: [i32; 2],
    },
    /// dolu alan
    Fill { points: Vec<P2> },
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Request {
    State,
    Pick {
        x: f64,
        y: f64,
        max: f64,
        visible: Vec<bool>,
    },
    Window {
        a: P2,
        b: P2,
        /// görünümün dönüklüğü, radyan
        #[serde(default)]
        turn: f64,
        crossing: bool,
        visible: Vec<bool>,
    },
    All {
        visible: Vec<bool>,
    },
    Snap {
        x: f64,
        y: f64,
        max: f64,
        from: Option<P2>,
        visible: Vec<bool>,
    },
    /// seçimin çizgileri: vurgu ve taşıma önizlemesi
    Outline {
        ids: Vec<u32>,
    },
    Info {
        ids: Vec<u32>,
    },
    /// nokta sayısı, katman katman
    Points,
    Add {
        shapes: Vec<Shape>,
        layer: Option<String>,
        color: Option<i32>,
    },
    Delete {
        ids: Vec<u32>,
    },
    Move {
        ids: Vec<u32>,
        d: P2,
        copy: bool,
    },
    Rotate {
        ids: Vec<u32>,
        c: P2,
        deg: f64,
        copy: bool,
    },
    Scale {
        ids: Vec<u32>,
        c: P2,
        k: f64,
        copy: bool,
    },
    Mirror {
        ids: Vec<u32>,
        a: P2,
        b: P2,
        copy: bool,
    },
    Offset {
        id: u32,
        distance: f64,
        side: P2,
    },
    Trim {
        id: u32,
        x: f64,
        y: f64,
        visible: Vec<bool>,
    },
    Extend {
        id: u32,
        x: f64,
        y: f64,
        visible: Vec<bool>,
    },
    /// `a` ve `b` aynı çoklu çizgi ise bütün köşeleri
    Fillet {
        a: u32,
        pa: P2,
        b: u32,
        pb: P2,
        r: f64,
    },
    Explode {
        ids: Vec<u32>,
    },
    Join {
        ids: Vec<u32>,
    },
    Split {
        id: u32,
        x: f64,
        y: f64,
    },
    /// köşeyi taşır; `to` yoksa siler
    Vertex {
        id: u32,
        index: usize,
        to: Option<P3>,
    },
    InsertVertex {
        id: u32,
        x: f64,
        y: f64,
    },
    /// verilen alanlar değişir
    Props {
        ids: Vec<u32>,
        layer: Option<String>,
        color: Option<i32>,
        height: Option<f64>,
        z: Option<f64>,
        text: Option<String>,
    },
    /// kenar uzunluklarını ya da alanı yazar
    Label {
        ids: Vec<u32>,
        area: bool,
        height: f64,
        digits: usize,
        layer: Option<String>,
    },
    /// katman ekler ya da verilen özelliklerini değiştirir
    Layer {
        name: String,
        #[serde(flatten)]
        style: LayerStyle,
    },
    /// seçili nesnelerin katmanları ([`Document::layers`] sırası)
    LayersOf {
        ids: Vec<u32>,
    },
    Linetypes,
    /// çizim sırası: öne ya da arkaya; `of` verilirse yalnız onun üstüne ya da altına
    Arrange {
        ids: Vec<u32>,
        front: bool,
        of: Option<u32>,
    },
    /// bütün taramaları ya da yazıları öne ya da arkaya
    ArrangeAll {
        what: Group,
        front: bool,
    },
    /// geçici olarak yalnız bunları gösterir ya da bunları gizler
    Veil {
        ids: Vec<u32>,
        only: bool,
    },
    Unveil,
    /// seçimin kutusu: x0, y0, x1, y1
    Extent {
        ids: Vec<u32>,
    },
    /// adında (nokta) ya da yazısında `text` geçenler; öyle başlayanlar önce, en çok `limit` tane
    Find {
        text: String,
        limit: usize,
    },
    /// noktayı içine alan en küçük kapalı çizginin kimliği (ada, parsel)
    Around {
        x: f64,
        y: f64,
    },
    Undo,
    Redo,
}

/// Birlikte sıralanan nesneler.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Group {
    Hatches,
    Texts,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LayerRow<'a> {
    name: &'a str,
    color: i32,
    visible: bool,
    count: u32,
    locked: bool,
    lineweight: i32,
    linetype: &'a str,
}
/// Değişiklikten sonraki hal.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct State<'a> {
    revision: u64,
    can_undo: bool,
    can_redo: bool,
    /// ekran tamponu baştan alınmalı
    stale: bool,
    /// geçici olarak gizlenen nesne var
    veiled: bool,
    hidden: Hidden,
    layers: Vec<LayerRow<'a>>,
    /// komutun eklediği nesneler
    added: Vec<u32>,
    /// değiştirilemeyip atlanan nesne sayısı
    skipped: usize,
}

/// Vurgulanacak nesnelerin en çok çizilecek noktası.
const OUTLINE: usize = 60_000;

impl Editor {
    pub fn call(&mut self, r: Request) -> Result<Value, Fault> {
        use Request::*;
        let mut skipped = 0;
        let added = match r {
            State => vec![],
            Pick { x, y, max, visible } => return Ok(json!(self.pick([x, y], max, &visible))),
            Window { a, b, turn, crossing, visible } => return Ok(json!(self.window_turned(a, b, turn, crossing, &visible))),
            All { visible } => return Ok(json!(self.window([f64::NEG_INFINITY; 2], [f64::INFINITY; 2], false, &visible))),
            Snap { x, y, max, from, visible } => return Ok(json!(self.snap([x, y], max, from, &visible))),
            Outline { ids } => return Ok(json!(self.outline(&ids))),
            Info { ids } => return Ok(self.info(&ids)),
            Points => return Ok(json!(self.points())),
            LayersOf { ids } => {
                let of = self.layer_index();
                let list: BTreeSet<usize> =
                    ids.iter().filter(|i| self.alive(**i)).map(|i| of(self.doc.entities.get(*i as usize).layer())).collect();
                return Ok(json!(list));
            }
            Extent { ids } => {
                self.ensure_boxes();
                let b = ids.iter().filter(|i| self.alive(**i)).fold(prims::EMPTY, |mut b, i| {
                    let q = self.boxes[*i as usize];
                    prims::put(&mut b, [q[0], q[1]]);
                    prims::put(&mut b, [q[2], q[3]]);
                    b
                });
                return Ok(if b[0] <= b[2] { json!(b) } else { Value::Null });
            }
            Linetypes => return Ok(json!(self.linetypes())),
            Find { text, limit } => return Ok(self.find(&text, limit)),
            Around { x, y } => {
                self.ensure_boxes();
                return Ok(json!(self.around([x, y])));
            }
            Add { shapes, layer, color } => {
                let list = shapes.iter().map(|s| shape(s, layer.as_deref(), color)).collect::<Result<Vec<_>, _>>()?;
                self.commit(vec![], &list)?
            }
            Delete { ids } => {
                let mut ids = self.group(&ids);
                skipped = self.unlocked(&mut ids)?;
                self.commit(ids, &[])?
            }
            Move { ids, d, copy } => self.turned(&ids, &Affine::translate(d[0], d[1]), copy, &mut skipped)?,
            Rotate { ids, c, deg, copy } => self.turned(&ids, &about(c, Affine::rotate(deg)), copy, &mut skipped)?,
            Scale { ids, c, k, copy } => {
                if k <= 0.0 {
                    return Err(Fault::Invalid);
                }
                self.turned(&ids, &about(c, Affine::scaling(k, k)), copy, &mut skipped)?
            }
            Mirror { ids, a, b, copy } => {
                let l = dist(a, b);
                if l < 1e-9 {
                    return Err(Fault::Invalid);
                }
                let (ux, uy) = ((b[0] - a[0]) / l, (b[1] - a[1]) / l);
                let (p, q) = (ux * ux - uy * uy, 2.0 * ux * uy);
                self.turned(&ids, &about(a, Affine { a: p, b: q, c: q, d: -p, e: 0.0, f: 0.0 }), copy, &mut skipped)?
            }
            Offset { id, distance, side } => {
                let mut e = self.entity(id)?;
                if !crate::flatten(&mut e) {
                    return Err(Fault::Unsupported);
                }
                let t = Track::of(&e).ok_or(Fault::Unsupported)?;
                finite(&[distance])?;
                let sign = if left_of(&t, side) { 1.0 } else { -1.0 };
                let o = t.offset(sign * distance.abs()).ok_or(Fault::TooLarge)?;
                self.commit(vec![], &[o.entity(&e)])?
            }
            Trim { id, x, y, visible } => {
                let e = self.entity(id)?;
                self.ensure_boxes();
                let b = self.boxes[id as usize];
                let others = self.others(id, &b, &visible);
                self.commit(vec![id], &ops::trim(&e, [x, y], &others)?)?
            }
            Extend { id, x, y, visible } => {
                let e = self.entity(id)?;
                let others = self.others(id, &[f64::NEG_INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::INFINITY], &visible);
                self.commit(vec![id], &[ops::extend(&e, [x, y], &others)?])?
            }
            Fillet { a, pa, b, pb, r } => {
                finite(&[r])?;
                if r < 0.0 {
                    return Err(Fault::Invalid);
                }
                let x = self.entity(a)?;
                if a == b {
                    self.commit(vec![a], &[ops::fillet_all(&x, r)?])?
                } else {
                    let y = self.entity(b)?;
                    self.commit(vec![a, b], &ops::fillet(&x, pa, &y, pb, r)?)?
                }
            }
            Explode { ids } => {
                let mut ids = self.group(&ids);
                let locked = self.unlocked(&mut ids)?;
                let (mut done, mut out) = (vec![], vec![]);
                for id in &ids {
                    let mut e = self.entity(*id)?;
                    // blok gidince özniteliği düz yazıdır
                    let r = if e.tag.take().is_some() {
                        e.kind = Kind::Text;
                        Ok(vec![e])
                    } else {
                        ops::explode(&self.doc, &e)
                    };
                    if let Ok(parts) = r {
                        done.push(*id);
                        out.extend(parts);
                    }
                }
                skipped = locked + ids.len() - done.len();
                if done.is_empty() {
                    return Err(if ids.is_empty() { Fault::Nothing } else { Fault::Unsupported });
                }
                self.commit(done, &out)?
            }
            Join { mut ids } => {
                let locked = self.unlocked(&mut ids)?;
                let list = ids.iter().map(|i| self.entity(*i)).collect::<Result<Vec<_>, _>>()?;
                let made = ops::join(&list)?;
                let used: Vec<u32> = made.iter().flat_map(|m| m.1.iter().map(|k| ids[*k])).collect();
                skipped = locked + ids.len() - used.len();
                self.commit(used, &made.into_iter().map(|m| m.0).collect::<Vec<_>>())?
            }
            Split { id, x, y } => {
                let e = self.entity(id)?;
                self.commit(vec![id], &ops::split(&e, [x, y])?)?
            }
            Vertex { id, index, to } => {
                if let Some(p) = to {
                    finite(&p)?;
                }
                self.edit(&[id], |e| vertex(e, index, to))?
            }
            InsertVertex { id, x, y } => self.edit(&[id], |e| insert_vertex(e, [x, y]))?,
            Props { mut ids, layer, color, height, z, text } => {
                skipped = self.unlocked(&mut ids)?;
                finite(&[height.unwrap_or(1.0), z.unwrap_or(0.0)])?;
                if height.is_some_and(|h| h <= 0.0) {
                    return Err(Fault::Invalid);
                }
                self.edit(&ids, |e| {
                    let before = e.clone();
                    let is_text = matches!(e.kind, Kind::Text | Kind::Attrib | Kind::MText);
                    if let Some(l) = &layer {
                        e.layer = Some(l.clone());
                    }
                    if let Some(c) = color {
                        (e.color, e.true_color) = (c, None);
                    }
                    if let (Some(h), true) = (height, is_text) {
                        e.f[3] = h;
                    }
                    if let (Some(s), true) = (&text, is_text) {
                        e.s = vec![Some(if e.kind == Kind::MText { s.replace('\n', "\\P") } else { s.replace('\n', " ") })];
                    }
                    if let Some(z) = z {
                        set_z(e, z);
                    }
                    *e != before
                })?
            }
            Label { ids, area, height, digits, layer } => {
                if height.is_nan() || height <= 0.0 {
                    return Err(Fault::Invalid);
                }
                let mut out = vec![];
                for id in &ids {
                    let mut e = self.entity(*id)?;
                    if crate::flatten(&mut e) {
                        if let Some(t) = Track::of(&e) {
                            labels(&t, area, height, digits.min(6), &mut out);
                        }
                    }
                }
                out.iter_mut().for_each(|e| e.layer = Some(layer.clone().unwrap_or_else(|| "0".into())));
                if out.is_empty() {
                    return Err(Fault::Unsupported);
                }
                self.commit(vec![], &out)?
            }
            Layer { name, style } => {
                self.set_layer(&name, &style)?;
                vec![]
            }
            Arrange { mut ids, front, of } => {
                skipped = self.unlocked(&mut ids)?;
                self.arrange(&ids, front, of)?
            }
            ArrangeAll { what, front } => {
                let of = |e: &pegax_model::EntRef| match what {
                    Group::Hatches => matches!(e.kind(), Kind::Hatch | Kind::Solid | Kind::Trace),
                    Group::Texts => matches!(e.kind(), Kind::Text | Kind::MText),
                };
                let t = &self.doc.entities;
                let mut ids: Vec<u32> = (0..t.len()).filter(|i| of(&t.get(*i)) && self.alive(*i as u32)).map(|i| i as u32).collect();
                skipped = self.unlocked(&mut ids)?;
                self.arrange(&ids, front, None)?
            }
            Veil { ids, only } => {
                self.veil(&ids, only);
                vec![]
            }
            Unveil => {
                self.unveil();
                vec![]
            }
            Undo => {
                self.undo();
                vec![]
            }
            Redo => {
                self.redo();
                vec![]
            }
        };
        Ok(self.state(added, skipped))
    }

    /// Değişiklikten sonra arayüzün bilmesi gerekenler.
    pub fn state(&self, added: Vec<u32>, skipped: usize) -> Value {
        let rows = self.doc.layers.iter().zip(self.counts());
        json!(State {
            revision: self.revision(),
            can_undo: self.at > self.restored as usize,
            can_redo: self.at < self.steps.len(),
            stale: self.stale,
            veiled: self.is_veiled(),
            hidden: self.hidden(),
            layers: rows
                .map(|(l, count)| LayerRow {
                    name: &l.name,
                    color: l.color,
                    visible: l.visible,
                    count,
                    locked: l.locked,
                    lineweight: l.saved.lineweight,
                    linetype: l.linetype.as_deref().filter(|t| !t.is_empty()).unwrap_or("Continuous"),
                })
                .collect(),
            added,
            skipped,
        })
    }

    fn turned(&mut self, ids: &[u32], t: &Affine, copy: bool, skipped: &mut usize) -> Result<Vec<u32>, Fault> {
        let (added, n) = self.transform(ids, t, copy)?;
        *skipped = n;
        Ok(added)
    }

    pub fn outline(&self, ids: &[u32]) -> Vec<Vec<P2>> {
        let mut out: Vec<Vec<P2>> = vec![];
        let mut n = 0;
        for id in self.group(ids) {
            let mut add = |p: Vec<P2>| {
                n += p.len();
                // art arda gelen parçalar tek çizgidir
                match out.last_mut() {
                    Some(l) if l.last() == p.first() => l.extend(&p[1..]),
                    _ => out.push(p),
                }
            };
            for q in prims::of(&self.doc, id as usize) {
                match q {
                    Prim::Curve { el: El::Seg(a, b), .. } => add(vec![a, b]),
                    Prim::Curve { el: el @ El::Arc(a), .. } => {
                        let k = ((a.sweep.abs() * 12.0).ceil() as usize).max(2);
                        add((0..=k).map(|i| el.at(i as f64 / k as f64)).collect());
                    }
                    Prim::Area(mut a) => {
                        a.push(a[0]);
                        add(a);
                    }
                    // sıfır boylu çizgi: arayüz işaret koyar
                    Prim::Node { p, .. } => add(vec![[p[0], p[1]]; 2]),
                }
            }
            if n > OUTLINE {
                break;
            }
        }
        out
    }

    /// Kapalı çizginin içindeki yazılardan ortasına en yakın olanı ve yeri: parsel, yapı, alan adı. Nokta bulunan
    /// katmandaki yazı o noktanın adı ya da kotudur, alana ad olmaz.
    fn name_in(&self, t: &Track) -> Option<(String, P2, u32)> {
        let v = outline(t);
        let c = centroid(&v);
        let shown = || self.doc().entities.iter().filter(|e| !e.is_hidden() && !e.is_paper());
        let of_points: std::collections::HashSet<_> = shown().filter(|e| e.kind() == Kind::Point).map(|e| e.layer()).collect();
        let texts = shown().filter(|e| matches!(e.kind(), Kind::Text | Kind::MText) && !of_points.contains(&e.layer()));
        let inside = texts.filter_map(|e| {
            let p = [*e.f().first()?, *e.f().get(1)?];
            prims::inside(&v, p).then(|| (dist(p, c), e))
        });
        let (_, e) = inside.min_by(|a, b| a.0.total_cmp(&b.0))?;
        let id = e.id();
        let e = Entity::of(self.doc(), &e);
        let s = e.s.first().cloned().flatten()?;
        let s = if e.kind == Kind::MText { pegax_model::mtext::parse(&s).text } else { s };
        let at = [e.f[0], e.f[1]];
        Some((s.lines().next()?.trim().to_owned(), at, id)).filter(|s| !s.0.is_empty())
    }
    /// Katman adı, nokta sayısı; çok noktalıdan aza.
    fn points(&self) -> Vec<(String, usize)> {
        let mut n: BTreeMap<String, usize> = BTreeMap::new();
        for e in self.doc().entities.iter().filter(|e| e.kind() == Kind::Point && !e.is_hidden() && !e.is_paper()) {
            *n.entry(self.doc().name(e.layer()).unwrap_or("0").to_owned()).or_default() += 1;
        }
        let mut n: Vec<_> = n.into_iter().collect();
        n.sort_by_key(|(_, k)| std::cmp::Reverse(*k));
        n
    }
    fn find(&self, text: &str, limit: usize) -> Value {
        let q = text.trim().to_lowercase();
        let mut found = vec![];
        for e in self.doc().entities.iter().filter(|e| !q.is_empty() && !e.is_hidden() && !e.is_paper()) {
            let point = e.kind() == Kind::Point;
            if !point && !matches!(e.kind(), Kind::Text | Kind::MText) {
                continue;
            }
            let Some(s) = e.str(0) else { continue };
            // biçimli yazının kodları ancak eşleşebilecekse ayıklanır
            let s = if e.kind() == Kind::MText { pegax_model::mtext::parse(s).text } else { s.to_owned() };
            let Some(at) = s.to_lowercase().find(&q) else { continue };
            if let [x, y, ..] = *e.f() {
                let rank = (at > 0, s.chars().count(), !point);
                found.push((rank, e.id(), json!({"id": e.id(), "point": point, "name": s.lines().next().unwrap_or("").trim(), "layer": self.doc().name(e.layer()), "x": x, "y": y})));
            }
        }
        found.sort_by_key(|f| (f.0, f.1));
        found.into_iter().take(limit).map(|f| f.2).collect()
    }
    fn around(&self, p: P2) -> Option<u32> {
        let mut best: Option<(f64, u32)> = None;
        for e in self.doc().entities.iter().filter(|e| !e.is_hidden() && !e.is_paper()) {
            let b = self.boxes[e.id() as usize];
            let within = b[0] <= p[0] && p[0] <= b[2] && b[1] <= p[1] && p[1] <= b[3];
            if !within || !matches!(e.kind(), Kind::LwPolyline | Kind::Polyline | Kind::Circle | Kind::Spline) {
                continue;
            }
            let t = ops::to_track(&Entity::of(self.doc(), &e)).filter(|t| t.closed);
            let Some((t, area)) = t.map(|t| {
                let a = t.area().abs();
                (t, a)
            }) else {
                continue;
            };
            if best.is_none_or(|b| area < b.0) && prims::inside(&outline(&t), p) {
                best = Some((area, e.id()));
            }
        }
        best.map(|b| b.1)
    }
    fn info(&self, ids: &[u32]) -> Value {
        let list: Vec<Entity> = ids.iter().filter_map(|i| self.entity(*i).ok()).collect();
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        let (mut length, mut area) = (0.0, 0.0);
        let mut measured = false;
        for e in &list {
            *kinds.entry(format!("{:?}", e.kind)).or_default() += 1;
            if let Some(t) = ops::to_track(e) {
                measured = true;
                length += t.length();
                area += if t.closed { t.area().abs() } else { 0.0 };
            }
        }
        let common = |f: &dyn Fn(&Entity) -> Value| {
            let first = list.first().map(f);
            first.filter(|v| list.iter().all(|e| f(e) == *v)).unwrap_or(Value::Null)
        };
        let mut single = if let [e] = &list[..] { single(e) } else { Value::Null };
        if let [e] = &list[..] {
            let name = ops::to_track(e).filter(|t| t.closed).and_then(|t| self.name_in(&t));
            single["title_at"] = json!(name.as_ref().map(|n| n.1));
            single["title_id"] = json!(name.as_ref().map(|n| n.2));
            single["title"] = json!(name.map(|n| n.0));
        }
        json!({
            "count": list.len(),
            "kinds": kinds,
            "layer": common(&|e| json!(e.layer.as_deref().unwrap_or("0"))),
            "color": common(&|e| json!(e.color)),
            "length": measured.then_some(length),
            "area": (area > 0.0).then_some(area),
            "single": single,
        })
    }
}

fn about(c: P2, t: Affine) -> Affine {
    Affine::translate(c[0], c[1]).then(&t).then(&Affine::translate(-c[0], -c[1]))
}

/// Nokta, yolun en yakın parçasının solunda mı?
fn left_of(t: &Track, p: P2) -> bool {
    let (k, _) = t.nearest(p);
    let i = (k as usize).min(t.els.len() - 1);
    let side = |e: &El| match e {
        El::Seg(a, b) => (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]),
        El::Arc(a) => (a.r - dist(p, a.c)) * a.sweep.signum(),
    };
    let s = side(&t.els[i]);
    // en yakın yer köşeyse komşu parçaya da bakılır: dışarıdaki köşenin iki yanı ayrı söyleyebilir
    let u = k - i as f64;
    let n = t.els.len();
    let other = if u < 1e-9 && (i > 0 || t.closed) {
        Some((i + n - 1) % n)
    } else if u > 1.0 - 1e-9 && (i + 1 < n || t.closed) {
        Some((i + 1) % n)
    } else {
        None
    };
    match other.map(|j| (side(&t.els[j]), if j == (i + 1) % n { (i, j) } else { (j, i) })) {
        Some((o, (a, b))) if (o > 0.0) != (s > 0.0) => {
            // dışbükey köşede ikisi de solda olmalı, içbükeyde biri yeter
            let (d, e) = (heading(&t.els[a], 1.0), heading(&t.els[b], 0.0));
            d[0] * e[1] - d[1] * e[0] <= 0.0
        }
        _ => s > 0.0,
    }
}
/// Parçanın bir ucundaki doğrultu.
fn heading(e: &El, t: f64) -> P2 {
    match e {
        El::Seg(a, b) => [b[0] - a[0], b[1] - a[1]],
        El::Arc(a) => {
            let p = a.at(t);
            [-(p[1] - a.c[1]) * a.sweep.signum(), (p[0] - a.c[0]) * a.sweep.signum()]
        }
    }
}

/// Üç noktadan geçen çember: merkez, yarıçap.
pub fn circle3(a: P2, b: P2, c: P2) -> Option<(P2, f64)> {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
    let d = 2.0 * (u[0] * v[1] - u[1] * v[0]);
    let (p, q) = (u[0] * u[0] + u[1] * u[1], v[0] * v[0] + v[1] * v[1]);
    if d.abs() < 1e-12 * p.max(q) {
        return None;
    }
    let o = [(v[1] * p - u[1] * q) / d, (u[0] * q - v[0] * p) / d];
    Some(([a[0] + o[0], a[1] + o[1]], hypot(o[0], o[1])))
}

/// Tek satır yazı.
pub fn text(p: P3, height: f64, rot: f64, s: &str, align: [i32; 2]) -> Entity {
    let second = align != [0, 0];
    let f = vec![p[0], p[1], p[2], height, rot, 1.0, 0.0, p[0], p[1]];
    let mut e = Entity::new(Kind::Text, f, vec![align[0], align[1], second as i32, -1, align[1]]);
    e.s = vec![Some(s.to_owned())];
    e
}
/// Kabarıklıklı köşelerden (x, y, kot, kabarıklık) nesne; kotları farklıysa 3B çoklu çizgi.
pub fn path(points: &[[f64; 4]], closed: bool) -> Option<Entity> {
    let mut v: Vec<[f64; 4]> = vec![];
    points.iter().for_each(|p| {
        if v.last().is_none_or(|q| q[..2] != p[..2]) {
            v.push(*p);
        }
    });
    if closed && v.len() > 2 && v[0][..2] == v[v.len() - 1][..2] {
        v.pop();
    }
    if v.len() < 2 {
        return None;
    }
    let straight = v.iter().all(|p| p[3] == 0.0);
    if v.len() == 2 && straight {
        return Some(Entity::new(Kind::Line, vec![v[0][0], v[0][1], v[0][2], v[1][0], v[1][1], v[1][2]], vec![]));
    }
    if v.iter().all(|p| p[2] == v[0][2]) {
        let mut f = vec![v[0][2]];
        v.iter().for_each(|p| f.extend([p[0], p[1], p[3]]));
        return Some(Entity::new(Kind::LwPolyline, f, vec![closed as i32]));
    }
    let like = Entity::new(Kind::Polyline, vec![], vec![8, 0, 0]);
    Some(polyline3(&like, &v.iter().map(|p| [p[0], p[1], p[2]]).collect::<Vec<_>>(), closed))
}

fn shape(s: &Shape, layer: Option<&str>, color: Option<i32>) -> Result<Entity, Fault> {
    let mut e = match s {
        Shape::Path { points, closed } => {
            finite(points.as_flattened())?;
            path(points, *closed).ok_or(Fault::Invalid)?
        }
        Shape::Circle { c, r, z } => {
            finite(&[c[0], c[1], *r, *z])?;
            if *r <= 0.0 {
                return Err(Fault::Invalid);
            }
            Entity::new(Kind::Circle, vec![c[0], c[1], *z, *r], vec![])
        }
        Shape::Arc { a, b, c, z } => {
            let (m, r) = circle3(*a, *b, *c).ok_or(Fault::Invalid)?;
            let angle = |p: &P2| to_degrees(atan2(p[1] - m[1], p[0] - m[0])).rem_euclid(360.0);
            let (s, t) = (angle(a), angle(c));
            // yay saat yönünün tersine çizilir: ortadaki nokta arada kalmalı
            let inner = (angle(b) - s).rem_euclid(360.0) < (t - s).rem_euclid(360.0);
            let (s, t) = if inner { (s, t) } else { (t, s) };
            Entity::new(Kind::Arc, vec![m[0], m[1], *z, r, s, t], vec![])
        }
        Shape::Point { p, name, code } => {
            finite(&p[..2])?;
            let mut e = Entity::new(Kind::Point, p.to_vec(), vec![]);
            let some = |s: &String| Some(s.trim().to_owned()).filter(|s| !s.is_empty());
            e.s = vec![some(name), some(code)];
            e
        }
        Shape::Text { p, height, rot, text: s, align } => {
            finite(&[p[0], p[1], p[2], *height, *rot])?;
            if *height <= 0.0 || s.trim().is_empty() {
                return Err(Fault::Invalid);
            }
            text(*p, *height, *rot, s, *align)
        }
        Shape::Fill { points } => {
            finite(points.as_flattened())?;
            if points.len() < 3 {
                return Err(Fault::Invalid);
            }
            let mut e = Entity::new(Kind::Hatch, vec![0.0], vec![]);
            let loops = vec![points.as_flattened().to_vec()];
            // 92: 1 dış sınır + 2 çoklu çizgi
            let h = pegax_model::hatch::Hatch {
                loops,
                loop_flags: vec![3],
                solid: true,
                scale: 1.0,
                kind: 1,
                name: "SOLID".into(),
                ..Default::default()
            };
            e.hatch = Some(h);
            e
        }
    };
    e.layer = Some(layer.unwrap_or("0").to_owned());
    if let Some(c) = color {
        e.color = c;
    }
    Ok(e)
}

/// Köşelerin yeri: `f` içindeki ilk sıra, adım, kotu var mı.
fn layout(e: &Entity) -> Option<(usize, usize, bool)> {
    match e.kind {
        Kind::Line => Some((0, 3, true)),
        Kind::LwPolyline => Some((1, 3, false)),
        Kind::Polyline if e.i[0] & (16 | 64) == 0 => Some((0, 4, true)),
        Kind::Leader => Some((0, 2, false)),
        _ => None,
    }
}

fn vertices(e: &Entity) -> Vec<P3> {
    match layout(e) {
        Some((first, step, z)) => e.f[first..]
            .chunks_exact(step)
            .map(|p| [p[0], p[1], if z { p[2] } else { e.z.unwrap_or(if first == 1 { e.f[0] } else { 0.0 }) }])
            .collect(),
        None if matches!(
            e.kind,
            Kind::Circle | Kind::Arc | Kind::Point | Kind::Text | Kind::Attrib | Kind::MText | Kind::Insert | Kind::Ellipse
        ) =>
        {
            let anchored = e.kind == Kind::Text && e.i[2] != 0 && (e.i[0] != 0 || e.i[1] != 0) && !matches!(e.i[0], 3 | 5);
            let (x, y) = if anchored { (e.f[7], e.f[8]) } else { (e.f[0], e.f[1]) };
            vec![[x, y, if e.f[2].is_nan() { 0.0 } else { e.f[2] }]]
        }
        None => vec![],
    }
}

fn vertex(e: &mut Entity, k: usize, to: Option<P3>) -> bool {
    if !crate::flatten(e) {
        return false;
    }
    let v = vertices(e);
    let (Some(old), Some((first, step, z))) = (v.get(k), layout(e)) else {
        // tek yerli nesne: bütünü taşınır
        let (Some(p), Some(q)) = (to, v.get(k)) else { return false };
        let moved = crate::transform(e, &Affine::translate(p[0] - q[0], p[1] - q[1]));
        if moved && p[2] != q[2] {
            set_z(e, p[2]);
        }
        return moved;
    };
    let at = first + k * step;
    match to {
        Some(p) => {
            (e.f[at], e.f[at + 1]) = (p[0], p[1]);
            if z {
                e.f[at + 2] = p[2];
            } else if e.kind == Kind::LwPolyline && p[2] != old[2] {
                // tek köşesinin kotu değişen düz çoklu çizgi 3B olur; yayı varsa olamaz
                if e.f[1..].chunks_exact(3).any(|v| v[2] != 0.0) {
                    return false;
                }
                let mut v = v;
                v[k] = p;
                let closed = e.i[0] & 1 != 0;
                *e = polyline3(e, &v, closed);
            }
        }
        None => {
            if e.kind == Kind::Line || v.len() <= 2 {
                return false;
            }
            e.f.drain(at..at + step);
            if e.kind == Kind::Polyline {
                e.i.remove(3 + k);
            }
        }
    }
    true
}

/// Nesnenin `from`'daki köşelerini `to`'ya taşır; kotları ve öteki köşeleri kalır.
pub fn move_vertices(e: &mut Entity, from: P2, to: P2, tol: f64) -> bool {
    let near = |p: &P3| crate::prims::dist([p[0], p[1]], from) <= tol;
    let hits: Vec<(usize, P3)> = vertices(e).into_iter().enumerate().filter(|v| near(&v.1)).collect();
    hits.into_iter().fold(false, |done, (k, p)| vertex(e, k, Some([to[0], to[1], p[2]])) || done)
}

fn insert_vertex(e: &mut Entity, p: P2) -> bool {
    if !crate::flatten(e) || !matches!(e.kind, Kind::LwPolyline | Kind::Polyline | Kind::Line) {
        return false;
    }
    let Some(mut t) = Track::of(e) else { return false };
    let (k, _) = t.nearest(p);
    let i = (k as usize).min(t.els.len() - 1);
    let u = k - i as f64;
    if !(1e-9..=1.0 - 1e-9).contains(&u) {
        return false;
    }
    let z = t.z_at(k);
    let el = t.els[i];
    t.els.splice(i..=i, [el.part(0.0, u), el.part(u, 1.0)]);
    t.z.insert(i + 1, z);
    if e.kind == Kind::Line {
        e.kind = Kind::LwPolyline;
        e.i = vec![0];
    }
    *e = t.entity(e);
    true
}

/// Nesneyi bir kota indirir.
pub fn set_z(e: &mut Entity, z: f64) {
    match e.kind {
        Kind::Line | Kind::Face3d => e.f.chunks_exact_mut(3).for_each(|p| p[2] = z),
        Kind::Polyline => e.f.chunks_exact_mut(4).for_each(|p| p[2] = z),
        Kind::LwPolyline | Kind::Hatch => e.f[0] = z,
        Kind::Circle | Kind::Arc | Kind::Point | Kind::Text | Kind::Attrib | Kind::MText | Kind::Insert | Kind::Ellipse => e.f[2] = z,
        _ => return,
    }
    if e.z.is_some() {
        e.z = Some(z);
    }
}

/// Çizginin köşeleri; yaylar 16 kirişle.
fn outline(t: &Track) -> Vec<P2> {
    let of = |e: &El| if matches!(e, El::Arc(_)) { 16 } else { 1 };
    t.els.iter().flat_map(|e| (0..of(e)).map(move |k| e.at(k as f64 / of(e) as f64))).collect()
}

fn single(e: &Entity) -> Value {
    let mut w = e.clone();
    crate::flatten(&mut w);
    let t = ops::to_track(e);
    let is_text = matches!(e.kind, Kind::Text | Kind::Attrib | Kind::MText);
    let s = |k: usize| e.s.get(k).cloned().flatten();
    json!({
        "kind": format!("{:?}", e.kind),
        "vertices": vertices(&w),
        "closed": t.as_ref().is_some_and(|t| t.closed),
        "curved": t.as_ref().is_some_and(|t| t.els.iter().any(|e| matches!(e, El::Arc(_)))),
        "text": is_text.then(|| if e.kind == Kind::MText { pegax_model::mtext::parse(&s(0).unwrap_or_default()).text } else { s(0).unwrap_or_default() }),
        "height": is_text.then(|| e.f[3]),
        "radius": matches!(e.kind, Kind::Circle | Kind::Arc).then(|| w.f[3]),
        "name": if matches!(e.kind, Kind::Point | Kind::Insert | Kind::Dimension) { s(0) } else { None },
        "code": if e.kind == Kind::Point { s(1) } else { None },
    })
}

/// Kenarın ortasına, okunur yönde, dışında kalacak biçimde uzunluğu; alanda ağırlık merkezine alanı.
fn labels(t: &Track, area: bool, height: f64, digits: usize, out: &mut Vec<Entity>) {
    if area {
        if !t.closed {
            return;
        }
        let v: Vec<P2> = t.els.iter().map(|e| e.at(0.0)).collect();
        let c = centroid(&v);
        out.push(text([c[0], c[1], 0.0], height, 0.0, &format!("{:.*} m²", digits, t.area().abs()), [1, 2]));
        return;
    }
    let inside = if t.closed { t.area().signum() } else { -1.0 };
    for e in &t.els {
        let m = e.at(0.5);
        let d = heading(e, 0.5);
        let l = hypot(d[0], d[1]);
        // dışarı bakan dik
        let n = [d[1] / l * inside, -d[0] / l * inside];
        let gap = height * 0.4;
        let mut rot = to_degrees(atan2(d[1], d[0])).rem_euclid(360.0);
        let turn = rot > 90.0 + 1e-6 && rot <= 270.0 + 1e-6;
        if turn {
            rot -= 180.0;
        }
        // yazının üst yönü dışarıyı gösteriyorsa taban, yoksa üst kenar çizgiye yakındır
        let up = [-pegax_geom::math::sin(rot.to_radians()), pegax_geom::math::cos(rot.to_radians())];
        let v = if up[0] * n[0] + up[1] * n[1] > 0.0 { 1 } else { 3 };
        let p = [m[0] + n[0] * gap, m[1] + n[1] * gap, 0.0];
        out.push(text(p, height, rot, &format!("{:.*}", digits, e.length()), [1, v]));
    }
}

/// Çokgenin ağırlık merkezi; içinde değilse içindeki bir nokta.
pub fn centroid(v: &[P2]) -> P2 {
    let o = v[0];
    let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
    for i in 0..v.len() {
        let (p, q) = (v[i], v[(i + 1) % v.len()]);
        let (p, q) = ([p[0] - o[0], p[1] - o[1]], [q[0] - o[0], q[1] - o[1]]);
        let c = p[0] * q[1] - q[0] * p[1];
        a += c;
        x += (p[0] + q[0]) * c;
        y += (p[1] + q[1]) * c;
    }
    if a == 0.0 {
        return o;
    }
    let c = [o[0] + x / (3.0 * a), o[1] + y / (3.0 * a)];
    if prims::inside(v, c) {
        return c;
    }
    // yatay kesitin en geniş iç aralığının ortası
    let mut xs: Vec<f64> = (0..v.len())
        .map(|i| (v[i], v[(i + 1) % v.len()]))
        .filter(|(p, q)| (p[1] > c[1]) != (q[1] > c[1]))
        .map(|(p, q)| p[0] + (q[0] - p[0]) * (c[1] - p[1]) / (q[1] - p[1]))
        .collect();
    xs.sort_by(f64::total_cmp);
    xs.chunks_exact(2).max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0]))).map_or(c, |w| [(w[0] + w[1]) / 2.0, c[1]])
}
