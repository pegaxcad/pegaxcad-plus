//! Revizyon karşılaştırma: açık çizim ile başka bir sürümünün (çizim ya da proje dosyası) farkı ve mühendislik sonucu.
//!
//! Dosyalar arasında kalıcı bir nesne kimliği yoktur (NCZ'de hiç, DWG'de kaydeden program yeniden numaralar); nesneler
//! içerikleriyle eşlenir: önce birebir aynılar, sonra geometrisi aynı olup özelliği değişenler, kalanlar türü, yeri ve biçimi en
//! yakın olanla. Eşi bulunmayan nesne eklenmiş ya da silinmiştir.

use crate::refs::gather;
use crate::task::{value, TaskError};
use crate::{Project, State, Work};
use pegax_edit::{to_track, Index};
use pegax_geom::math::hypot;
use pegax_model::{tessellate_some, wire, Document, Drawing, Entity, Kind};
use pegax_tin::prism::{self, Design};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

type P2 = [f64; 2];

/// Ekrandaki renkler: eklenen yeşil, silinen kırmızı, değişen sarı.
const COLORS: [i32; 3] = [0xFF2E_CC71_u32 as i32, 0xFFE7_4C3C_u32 as i32, 0xFFF1_C40F_u32 as i32];
/// Listeye giren en çok satır; sayılar tamdır.
const ROWS: usize = 5000;
/// Biçimi aynı kalıp yeri değişen nesne en çok bu kadar (m) ya da boyunun üç katı uzakta aranır.
const REACH: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    Added,
    Removed,
    Changed,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub what: What,
    pub kind: Kind,
    pub layer: String,
    /// açık çizimdeki nesne; silinende yok
    pub id: Option<u32>,
    /// öteki sürümdeki nesne; eklenende yok
    pub old: Option<u32>,
    /// değişenler: `moved`, `shape`, `level`, `text`, `block`, `layer`, `color`, `linetype`, `lineweight`, `data`, `style`
    pub how: Vec<&'static str>,
    #[serde(rename = "box")]
    pub bounds: [f64; 4],
    /// yer değiştirme, m
    pub shift: Option<f64>,
    /// kapalı şeklin eski ve yeni alanı
    pub area: Option<[f64; 2]>,
    pub text: Option<[String; 2]>,
    /// eski ve yeni katman
    pub layers: Option<[String; 2]>,
}
/// Katmanın iki sürümdeki toplamları: `[eski, yeni]`.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Sum {
    pub name: String,
    pub count: [usize; 2],
    pub length: [f64; 2],
    pub area: [f64; 2],
}
/// İki zeminin ortak alanında eskiden yeniye: yükselen (dolgu) ve alçalan (kazı) hacim.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Ground {
    pub cut: f64,
    pub fill: f64,
    pub area: f64,
}
/// Hesap sonucu: `[eski, yeni]`; bulunmayan sürümde yok.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Figure {
    pub name: &'static str,
    pub value: [Option<f64>; 2],
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Difference {
    /// eklenen, silinen, değişen
    pub counts: [usize; 3],
    pub same: usize,
    pub rows: Vec<Row>,
    /// farklı katmanlar
    pub layers: Vec<Sum>,
    pub total: Sum,
    pub ground: Option<Ground>,
    pub figures: Vec<Figure>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    /// `path`: eski sürüm, çizim ya da proje. `state`: açık çalışma; arazi ayarı eski sürümde yoksa oradan alınır.
    Compare {
        path: PathBuf,
        state: Box<State>,
        /// bundan küçük yer farkı değişiklik sayılmaz, m
        #[serde(default = "tolerance")]
        tolerance: f64,
    },
    Clear,
}
fn tolerance() -> f64 {
    1e-4
}

/// Karşılaştırılan nesne; öznitelikler yerleşimiyle birliktedir.
struct Item {
    id: u32,
    e: Entity,
    attributes: Vec<Entity>,
    verts: Vec<P2>,
    bounds: [f64; 4],
    /// yer ve biçim, özellikler
    shape: u64,
    props: u64,
}
impl Item {
    fn size(&self) -> f64 {
        hypot(self.bounds[2] - self.bounds[0], self.bounds[3] - self.bounds[1])
    }
    fn layer(&self) -> &str {
        self.e.layer.as_deref().filter(|l| !l.is_empty()).unwrap_or("0")
    }
    fn area(&self) -> Option<f64> {
        to_track(&self.e).filter(|t| t.closed).map(|t| t.area().abs())
    }
}

/// Nesnenin yerini belirleyen noktalar.
fn verts(e: &Entity) -> Vec<P2> {
    let f = &e.f;
    let every = |from: usize, n: usize| f[from.min(f.len())..].chunks_exact(n).map(|c| [c[0], c[1]]).collect::<Vec<P2>>();
    let mut v = match e.kind {
        Kind::Line => every(0, 3),
        Kind::LwPolyline => every(1, 3),
        Kind::Polyline => every(0, 4),
        Kind::Face3d | Kind::Solid | Kind::Trace => every(0, 3),
        Kind::Leader | Kind::Ole2Frame => every(0, 2),
        Kind::Circle | Kind::Arc => {
            let r = f[3];
            vec![[f[0] - r, f[1]], [f[0], f[1] - r], [f[0] + r, f[1]], [f[0], f[1] + r]]
        }
        Kind::Ellipse => vec![[f[0] - f[3], f[1] - f[4]], [f[0] + f[3], f[1] + f[4]]],
        Kind::Spline => {
            let n: usize = e.i[1..3].iter().map(|n| *n as usize).sum();
            f[..n.min(f.len())].as_chunks::<2>().0.to_vec()
        }
        Kind::Hatch => e.outline.as_deref().unwrap_or(&[]).as_chunks::<2>().0.to_vec(),
        _ => every(0, 3).into_iter().take(1).collect(),
    };
    v.retain(|p| p[0].is_finite() && p[1].is_finite());
    v
}

/// Sayılar toleransa yuvarlanır: sınırda ayrı düşen aynı nesne, eşlenince [`how`] ile elenir.
struct Mix {
    h: DefaultHasher,
    tol: f64,
}
impl Mix {
    fn num(&mut self, v: f64) {
        // −0 ile 0 aynıdır
        let q = (v / self.tol).round() + 0.0;
        if v.is_finite() { q.to_bits() } else { u64::MAX }.hash(&mut self.h);
    }
    fn nums(&mut self, v: &[f64]) {
        v.len().hash(&mut self.h);
        v.iter().for_each(|v| self.num(*v));
    }
}
/// Blok adı; adsız blok (`*D12`) her kayıtta yeniden adlandırılır, içeriğiyle tanınır.
fn block_key(name: &str, blocks: &HashMap<String, u64>) -> (String, u64) {
    let key = name.to_uppercase();
    let content = blocks.get(&key).copied().unwrap_or(0);
    (if key.starts_with('*') { String::new() } else { key }, content)
}
fn shape_of(e: &Entity, m: &mut Mix, blocks: &HashMap<String, u64>) {
    std::mem::discriminant(&e.kind).hash(&mut m.h);
    m.nums(&e.f);
    e.i.hash(&mut m.h);
    m.nums(&e.normal);
    m.num(e.ocs_z);
    m.num(e.width);
    if let Some(w) = &e.widths {
        m.nums(w);
    }
    if let Some(z) = e.z {
        m.num(z);
    }
    if let Some(c) = &e.clip {
        m.nums(c);
    }
    if let Some(o) = &e.outline {
        m.nums(o);
    }
    if matches!(e.kind, Kind::Insert | Kind::Dimension) {
        e.s.first().and_then(Option::as_deref).map(|n| block_key(n, blocks)).hash(&mut m.h);
    }
}
fn props_of(e: &Entity, h: &mut DefaultHasher) {
    let free = |s: &Option<String>| s.as_ref().filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("bylayer")).map(|s| s.to_uppercase());
    e.layer.as_deref().filter(|l| !l.is_empty()).unwrap_or("0").hash(h);
    (e.color, e.true_color, e.lineweight.filter(|w| *w != -1), free(&e.linetype)).hash(h);
    if !matches!(e.kind, Kind::Insert | Kind::Dimension) {
        e.s.hash(h);
    }
    (e.style.as_deref(), e.transparency).hash(h);
    // desenin ve ek verinin alanları çoktur: yazılı hali yeter
    format!("{:?}{:?}", e.hatch, e.data).hash(h);
}
/// Blokların içeriği, iç içe olanlarla.
fn blocks_of(doc: &Document, tol: f64) -> HashMap<String, u64> {
    let mut out: HashMap<String, u64> = HashMap::new();
    // iç içe blokta sıra bilinmez: birkaç geçişte dıştakiler de içtekinin değişikliğini alır
    for _ in 0..4 {
        let before = out.clone();
        for b in doc.blocks().iter().filter(|b| !b.gone) {
            let mut m = Mix { h: DefaultHasher::new(), tol };
            m.nums(&b.base);
            for r in b.entities.clone().map(|k| doc.block_entities.get(k as usize)) {
                let e = Entity::of(doc, &r);
                shape_of(&e, &mut m, &before);
                props_of(&e, &mut m.h);
            }
            out.insert(b.name.to_uppercase(), m.h.finish());
        }
        if out == before {
            break;
        }
    }
    out
}

fn items(doc: &Document, blocks: &HashMap<String, u64>, tol: f64) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for r in doc.entities.iter().filter(|r| !r.is_deleted() && !r.is_paper()) {
        let e = Entity::of(doc, &r);
        if e.kind == Kind::Attrib {
            if let Some(last) = out.last_mut().filter(|l| l.e.kind == Kind::Insert) {
                last.attributes.push(e);
                continue;
            }
        }
        let verts = verts(&e);
        let bounds = verts.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
            [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
        });
        out.push(Item { id: r.id(), e, attributes: vec![], verts, bounds, shape: 0, props: 0 });
    }
    for x in &mut out {
        let mut m = Mix { h: DefaultHasher::new(), tol };
        shape_of(&x.e, &mut m, blocks);
        x.shape = m.h.finish();
        let mut h = DefaultHasher::new();
        props_of(&x.e, &mut h);
        for a in &x.attributes {
            let mut m = Mix { h: DefaultHasher::new(), tol };
            shape_of(a, &mut m, blocks);
            m.h.finish().hash(&mut h);
            props_of(a, &mut h);
        }
        x.props = h.finish();
    }
    out
}

/// İki şeklin köşeleri arasındaki ortalama en yakın uzaklık.
fn apart(a: &[P2], b: &[P2]) -> f64 {
    /// uzun çizgide köşelerin bu kadarına bakılır
    const LOOK: usize = 200;
    let one = |a: &[P2], b: &[P2]| {
        let step = a.len().div_ceil(LOOK);
        let v = a.iter().step_by(step).map(|p| b.iter().map(|q| hypot(p[0] - q[0], p[1] - q[1])).fold(f64::INFINITY, f64::min));
        v.sum::<f64>() / a.len().div_ceil(step) as f64
    };
    if a.is_empty() || b.is_empty() {
        return if a.len() == b.len() { 0.0 } else { f64::INFINITY };
    }
    one(a, b).max(one(b, a))
}
/// Bütün köşeleri aynı kadar kaymışsa kayma.
fn slid(a: &Item, b: &Item, tol: f64) -> Option<f64> {
    let (p, q) = (a.verts.first()?, b.verts.first()?);
    let d = [q[0] - p[0], q[1] - p[1]];
    let same = a.verts.len() == b.verts.len()
        && a.verts.iter().zip(&b.verts).all(|(p, q)| (q[0] - p[0] - d[0]).abs() <= tol && (q[1] - p[1] - d[1]).abs() <= tol);
    same.then(|| hypot(d[0], d[1]))
}
fn written(x: &Item) -> String {
    let own = if matches!(x.e.kind, Kind::Insert | Kind::Dimension) { None } else { x.e.s.first() };
    let list = own.into_iter().chain(x.attributes.iter().filter_map(|a| a.s.first())).flatten();
    list.map(|s| pegax_model::mtext::parse(s).text).collect::<Vec<_>>().join(" · ")
}

/// Eş olabilirler mi; olabilirse uzaklıkları (küçük olan önce eşlenir).
fn cost(a: &Item, b: &Item, tol: f64) -> Option<f64> {
    if a.e.kind != b.e.kind {
        return None;
    }
    let size = a.size().max(b.size());
    let near = (3.0 * size).max(REACH);
    let layer = if a.layer() == b.layer() { 0.0 } else { 0.5 * near };
    let d = match a.e.kind {
        Kind::Point | Kind::Text | Kind::MText | Kind::Attrib | Kind::Insert | Kind::Attdef => {
            let d = apart(&a.verts, &b.verts);
            let (s, t) = (written(a), written(b));
            // adı aynı nokta, yazısı aynı yazı yer değiştirmiş; yeri aynı olanın içeriği değişmiştir
            let block = a.e.kind != Kind::Insert || a.e.s.first() == b.e.s.first();
            match (block && s == t, s.is_empty()) {
                (true, false) => d,
                (true, true) => Some(d).filter(|d| *d <= if a.e.kind == Kind::Insert { REACH } else { 1.0 })?,
                _ => (d <= (a.e.f.get(3).copied().unwrap_or(0.0).abs()).clamp(tol, 1.0)).then_some(d + 0.5)?,
            }
        }
        _ => match slid(a, b, tol) {
            Some(d) => d,
            None => Some(apart(&a.verts, &b.verts)).filter(|d| *d <= 0.35 * size)?,
        },
    };
    (d <= near).then_some(d + layer)
}

/// Eşlenen iki nesnenin ayrılan yanları; boşsa aynıdırlar.
fn how(a: &Item, b: &Item, blocks: [&HashMap<String, u64>; 2], tol: f64) -> Vec<&'static str> {
    let mut out = vec![];
    let (x, y) = (&a.e, &b.e);
    let close = |p: &[f64], q: &[f64]| p.len() == q.len() && p.iter().zip(q).all(|(a, b)| (a - b).abs() <= tol || a.is_nan() && b.is_nan());
    let moved = slid(a, b, tol);
    if moved.is_some_and(|d| d > tol) {
        out.push("moved");
    }
    let geometry = |e: &Entity| {
        // yatay yer dışındaki sayılar: kot, yarıçap, kabarıklık
        let mut f = e.f.clone();
        let (from, n) = match e.kind {
            Kind::LwPolyline => (1, 3),
            Kind::Polyline => (0, 4),
            Kind::Spline | Kind::Leader | Kind::Ole2Frame => (0, 2),
            Kind::Circle | Kind::Arc | Kind::Ellipse | Kind::Hatch => (0, usize::MAX),
            _ => (0, 3),
        };
        let mut z = e.z.into_iter().chain([e.ocs_z]).collect::<Vec<f64>>();
        match e.kind {
            Kind::LwPolyline | Kind::Hatch => z.extend(f.first().copied()),
            Kind::Polyline => z.extend(f.iter().skip(2).step_by(4)),
            Kind::Line | Kind::Face3d | Kind::Solid | Kind::Trace => z.extend(f.iter().skip(2).step_by(3)),
            Kind::Spline | Kind::Leader | Kind::Ole2Frame => {}
            _ => z.extend(f.get(2)),
        }
        let len = f.len();
        for (i, v) in f.iter_mut().enumerate() {
            let flat = match (e.kind, n) {
                (Kind::LwPolyline | Kind::Hatch, _) if i == 0 => true,
                (_, usize::MAX) => i < 3,
                (Kind::LwPolyline, _) => (i - from) % n < 2,
                (Kind::Polyline, _) => i % n < 3,
                (Kind::Line | Kind::Face3d | Kind::Solid | Kind::Trace, _) => true,
                (Kind::Spline | Kind::Leader | Kind::Ole2Frame, _) => true,
                // yazının ikinci noktası da yerdir
                (Kind::Text | Kind::Attrib | Kind::Attdef, _) => i < 3 || i >= len.saturating_sub(2),
                _ => i < 3,
            };
            if flat {
                *v = 0.0;
            }
        }
        (f, z)
    };
    let ((f, z), (g, w)) = (geometry(x), geometry(y));
    let widths = |e: &Entity| e.widths.clone().unwrap_or_default();
    if moved.is_none() && !(a.verts.is_empty() && b.verts.is_empty())
        || !close(&f, &g)
        || x.i != y.i
        || !close(&widths(x), &widths(y))
        || (x.width - y.width).abs() > tol
    {
        out.push("shape");
    }
    if !close(&z, &w) {
        out.push("level");
    }
    let named = |e: &Entity, b| {
        matches!(e.kind, Kind::Insert | Kind::Dimension).then(|| e.s.first()?.as_deref().map(|n| block_key(n, b))).flatten()
    };
    if named(x, blocks[0]) != named(y, blocks[1]) {
        out.push("block");
    }
    let hidden = matches!(x.kind, Kind::Insert | Kind::Dimension);
    let values = |i: &Item| i.attributes.iter().map(|a| (a.tag.clone(), a.s.clone())).collect::<Vec<_>>();
    if !hidden && x.s != y.s || values(a) != values(b) {
        out.push("text");
    }
    if a.layer() != b.layer() {
        out.push("layer");
    }
    if (x.color, x.true_color) != (y.color, y.true_color) {
        out.push("color");
    }
    let free = |s: &Option<String>| s.as_ref().filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("bylayer")).map(|s| s.to_uppercase());
    if free(&x.linetype) != free(&y.linetype) {
        out.push("linetype");
    }
    if x.lineweight.filter(|w| *w != -1) != y.lineweight.filter(|w| *w != -1) {
        out.push("lineweight");
    }
    if x.style != y.style || x.transparency != y.transparency || x.hatch != y.hatch {
        out.push("style");
    }
    if x.data != y.data {
        out.push("data");
    }
    out
}

/// Farkın nesneleri: eklenen, silinen, değişen (yeni hali).
type Marks = [Vec<usize>; 3];

/// `old`'dan `new`'a fark.
pub fn difference(old: &Document, new: &Document, tol: f64) -> (Difference, Marks) {
    let tol = if tol.is_finite() { tol.clamp(1e-9, 1.0) } else { tolerance() };
    let blocks = [blocks_of(old, tol), blocks_of(new, tol)];
    let (a, b) = std::thread::scope(|s| {
        let a = s.spawn(|| items(old, &blocks[0], tol));
        let b = items(new, &blocks[1], tol);
        (a.join().expect("eski sürüm okunur"), b)
    });
    let mut mate: Vec<Option<usize>> = vec![None; a.len()];
    let mut taken = vec![false; b.len()];
    // önce birebir aynılar, sonra yalnız özelliği değişenler
    for props in [true, false] {
        let key = |x: &Item| (x.shape, if props { x.props } else { 0 });
        let mut of: HashMap<(u64, u64), Vec<usize>> = HashMap::new();
        for (j, y) in b.iter().enumerate().rev().filter(|(j, _)| !taken[*j]) {
            of.entry(key(y)).or_default().push(j);
        }
        for (i, x) in a.iter().enumerate() {
            if mate[i].is_none() {
                if let Some(j) = of.get_mut(&key(x)).and_then(Vec::pop) {
                    (mate[i], taken[j]) = (Some(j), true);
                }
            }
        }
    }
    let left: Vec<usize> = (0..b.len()).filter(|j| !taken[*j]).collect();
    let mut index = Index::default();
    index.extend(left.iter().map(|j| b[*j].bounds));
    // adı olan nokta uzakta da aranır
    let mut named: HashMap<String, Vec<usize>> = HashMap::new();
    for j in left.iter().filter(|j| b[**j].e.kind == Kind::Point) {
        named.entry(written(&b[*j])).or_default().push(*j);
    }
    let mut pairs: Vec<(f64, usize, usize)> = vec![];
    for (i, x) in a.iter().enumerate().filter(|(i, _)| mate[*i].is_none()) {
        let r = (3.0 * x.size()).max(REACH);
        let q = [x.bounds[0] - r, x.bounds[1] - r, x.bounds[2] + r, x.bounds[3] + r];
        let found = if q[0] <= q[2] { index.query(&q) } else { vec![] };
        pairs.extend(found.into_iter().map(|k| left[k as usize]).filter_map(|j| Some((cost(x, &b[j], tol)?, i, j))));
        if x.e.kind == Kind::Point {
            let w = written(x);
            // aynı adda tek nokta kaldıysa odur
            if let Some([j]) = named.get(&w).filter(|_| !w.is_empty()).map(|l| &l[..]) {
                pairs.push((apart(&x.verts, &b[*j].verts), i, *j));
            }
        }
    }
    pairs.sort_by(|p, q| p.0.total_cmp(&q.0).then((p.1, p.2).cmp(&(q.1, q.2))));
    for (_, i, j) in pairs {
        if mate[i].is_none() && !taken[j] {
            (mate[i], taken[j]) = (Some(j), true);
        }
    }

    let mut marks = Marks::default();
    let mut rows = vec![];
    let mut same = 0;
    let row = |what, x: &Item| Row {
        what,
        kind: x.e.kind,
        layer: x.layer().to_owned(),
        id: Some(x.id),
        old: None,
        how: vec![],
        bounds: x.bounds,
        shift: None,
        area: None,
        text: None,
        layers: None,
    };
    let all = |x: &Item| (x.id as usize..=x.id as usize + x.attributes.len()).collect::<Vec<_>>();
    for (i, x) in a.iter().enumerate() {
        let Some(y) = mate[i].map(|j| &b[j]) else {
            marks[1].extend(all(x));
            let area = x.area().map(|a| [a, 0.0]);
            rows.push(Row { id: None, old: Some(x.id), area, ..row(What::Removed, x) });
            continue;
        };
        if x.shape == y.shape && x.props == y.props {
            same += 1;
            continue;
        }
        let how = how(x, y, [&blocks[0], &blocks[1]], tol);
        if how.is_empty() {
            same += 1;
            continue;
        }
        marks[2].extend(all(y));
        let has = |k: &str| how.contains(&k);
        rows.push(Row {
            old: Some(x.id),
            shift: if has("moved") { slid(x, y, tol) } else { None },
            area: if has("shape") { x.area().zip(y.area()).map(|(a, b)| [a, b]) } else { None },
            text: has("text").then(|| [written(x), written(y)]),
            layers: has("layer").then(|| [x.layer().to_owned(), y.layer().to_owned()]),
            how,
            ..row(What::Changed, y)
        });
    }
    for (_, y) in b.iter().enumerate().filter(|(j, _)| !taken[*j]) {
        marks[0].extend(all(y));
        rows.push(Row { area: y.area().map(|a| [0.0, a]), ..row(What::Added, y) });
    }
    rows.sort_by_key(|r| r.what);
    let mut counts = [0; 3];
    rows.iter().for_each(|r| counts[r.what as usize] += 1);
    rows.truncate(ROWS);

    let mut layers: BTreeMap<String, Sum> = BTreeMap::new();
    let mut total = Sum::default();
    for (k, list) in [&a, &b].into_iter().enumerate() {
        for x in list {
            let t = to_track(&x.e);
            let (length, area) = t.map_or((0.0, 0.0), |t| (t.length(), if t.closed { t.area().abs() } else { 0.0 }));
            for s in [layers.entry(x.layer().to_owned()).or_default(), &mut total] {
                s.count[k] += 1;
                s.length[k] += length;
                s.area[k] += area;
            }
        }
    }
    let touched: Vec<&str> = rows.iter().flat_map(|r| r.layers.iter().flatten().map(|l| &l[..]).chain([&r.layer[..]])).collect();
    let layers = layers.into_iter().filter(|(n, _)| touched.contains(&&n[..])).map(|(name, s)| Sum { name, ..s }).collect();
    (Difference { counts, same, rows, layers, total, ground: None, figures: vec![] }, marks)
}

/// Çizim ya da proje dosyasını düzenlemeleriyle açar.
fn older(path: &Path) -> Result<(Work, Option<Project>), TaskError> {
    let io = |e: &dyn std::fmt::Display| TaskError::new("io", e);
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case(crate::EXTENSION)) {
        return Ok((Work::open(path.to_owned()).map_err(|e| io(&format!("{e:?}")))?.0, None));
    }
    let p = crate::open(path).map_err(|e| io(&e))?;
    let work = match p.drawing {
        _ if p.blank => Work::blank().0,
        Some(d) => Work::open(d).map_err(|e| io(&format!("{e:?}")))?.0,
        None => return Err(TaskError::new("compare_drawing", p.wanted)),
    };
    Ok((work, Some(p.project)))
}

/// Seçilen nesnelerin tek renkli çizimi.
fn painted(doc: &Document, ids: &[usize], color: i32, origin: P2) -> Drawing {
    let mut d = tessellate_some(doc, Default::default(), ids.iter().copied(), Some(origin));
    d.buckets.iter_mut().for_each(|b| b.color = color);
    d.fills.iter_mut().for_each(|f| f.color = color);
    for t in &mut d.texts {
        (t.color, t.para_color) = (color, None);
        t.runs.iter_mut().flatten().for_each(|r| r.color = 0);
    }
    // kapalı katmandaki değişiklik de görünür
    d.layers.iter_mut().for_each(|l| (l.color, l.visible) = (color, true));
    d
}

impl Work {
    /// Son karşılaştırmanın ekran verisi; katman adları `0|ad` eklenen, `1|ad` silinen, `2|ad` değişen.
    pub fn comparison(&self) -> Vec<u8> {
        self.compared.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub(crate) fn compare(&self, job: Job) -> Result<Value, TaskError> {
        let keep = |v: Vec<u8>| *self.compared.lock().unwrap_or_else(|e| e.into_inner()) = v;
        let Job::Compare { path, state, tolerance } = job else {
            keep(vec![]);
            return Ok(Value::Null);
        };
        let (old, project) = older(&path)?;
        // eski sürümün arazi ayarı: projesininki, yoksa açık çalışmanınki, katman adlarıyla
        let mine = Project::new(&path, &self.origin(), *state);
        let settings = match &project {
            Some(p) => old.restore(p).terrain.or_else(|| mine.restore(&old.origin()).terrain),
            None => mine.restore(&old.origin()).terrain,
        };
        let reports = settings.map(|s| old.current_terrain().update(&s)).into_iter().next();
        let (mut d, bytes) = {
            let (a, b) = (old.editor(), self.editor());
            let (d, marks) = difference(a.doc(), b.doc(), tolerance);
            let origin = (d.rows.iter().map(|r| r.bounds).find(|b| b[0].is_finite())).map_or([0.0; 2], |b| [b[0].floor(), b[1].floor()]);
            let docs = [b.doc(), a.doc(), b.doc()];
            let list: Vec<(u32, Arc<Drawing>)> = (0..3)
                .filter(|k| !marks[*k].is_empty())
                .map(|k| (k as u32, Arc::new(painted(docs[k], &marks[k], COLORS[k], origin))))
                .collect();
            (d, wire::encode(&gather(&list)))
        };
        keep(bytes);
        let now = mine.restore(&self.origin()).terrain.map(|s| self.current_terrain().update(&s));
        if let (Some(a), Some(b)) = (old.terrain().ground(), self.terrain().ground()) {
            // eski zeminden yenisine: yeni yüzey altta kaldıysa kazı
            let v = prism::volume(&a, Design::Surface(&b), None);
            d.ground = Some(Ground { cut: v.cut, fill: v.fill, area: v.area });
        }
        let of = |r: &Option<pegax_terrain::Report>| {
            let v = r.as_ref().and_then(|r| r.volume.as_ref());
            let w = r.as_ref().and_then(|r| r.road.as_ref());
            [v.map(|v| v.cut), v.map(|v| v.fill), w.map(|w| w.length), w.map(|w| w.cut), w.map(|w| w.fill), w.map(|w| w.strip)]
        };
        let names = ["cut", "fill", "roadLength", "roadCut", "roadFill", "roadStrip"];
        let figures = names.into_iter().zip(of(&reports).into_iter().zip(of(&now)));
        d.figures = figures.filter(|(_, (a, b))| a.is_some() || b.is_some()).map(|(name, (a, b))| Figure { name, value: [a, b] }).collect();
        value(d)
    }
}

/// Açık olmayan iki dosyanın farkı (sınama ve komut satırı).
pub fn files(old: &Path, new: &Path, tol: f64) -> Result<Difference, TaskError> {
    let (a, b) = (older(old)?, older(new)?);
    for (w, p) in [&a, &b] {
        if let Some(p) = p {
            w.restore(p);
        }
    }
    let (x, y) = (a.0.editor(), b.0.editor());
    Ok(difference(x.doc(), y.doc(), tol).0)
}
