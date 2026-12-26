//! Bağlı tarama ve dizi. Kaynağı değişince aynı adımda yeniden üretilir. Bağ değişmeyen bir kayıttır: üyelerinin hepsi
//! yaşıyorsa geçerlidir; bu yüzden geri alma ayrıca bir şey saklamaz.

use crate::link::Bind;
use crate::patterns::Fill;
use crate::prims::P2;
use crate::smooth::Smooth;
use crate::trace::{flat, trace};
use crate::track::Track;
use crate::{finite, flatten, prims, transform, Editor, Fault};
use pegax_geom::math::{atan2, to_degrees};
use pegax_geom::Affine;
use pegax_model::document::FLAG_LOCKED;
use pegax_model::hatch::Hatch;
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Taramanın sınırı.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bound {
    pub sources: Vec<u32>,
    /// kaynaklar çizgi ağıysa tıklanan yer; yoksa her kaynak kapalı bir halkadır
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<P2>,
}

/// Dizinin kuralı.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Spec {
    /// `u` sütunun, `v` satırın adımı
    Rect { rows: usize, columns: usize, u: P2, v: P2 },
    /// `step`: iki öğe arasındaki açı, derece; `rotate`: öğeler de döner
    Polar { c: P2, count: usize, step: f64, rotate: bool },
    /// yol boyunca; `spacing` yoksa öğeler eşit dağılır. `align`: öğeler yola göre döner
    Path { count: usize, spacing: Option<f64>, align: bool },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Series {
    pub sources: Vec<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<u32>,
    pub spec: Spec,
    pub copies: Vec<Vec<u32>>,
}
impl Series {
    pub fn members(&self) -> impl Iterator<Item = u32> + '_ {
        self.sources.iter().chain(self.copies.iter().flatten()).copied()
    }
    pub fn all(&self) -> impl Iterator<Item = u32> + '_ {
        self.members().chain(self.path)
    }
    pub(crate) fn mapped(&self, f: impl Fn(u32) -> Option<u32>) -> Option<Series> {
        let all = |v: &[u32]| v.iter().map(|i| f(*i)).collect::<Option<Vec<u32>>>();
        Some(Series {
            sources: all(&self.sources)?,
            path: self.path.map(|p| f(p).unwrap_or(p)),
            spec: self.spec.clone(),
            copies: self.copies.iter().map(|c| all(c)).collect::<Option<_>>()?,
        })
    }
}

/// Dizide en çok nesne.
pub const ARRAY: usize = 200_000;

impl Spec {
    pub fn count(&self) -> usize {
        match self {
            Spec::Rect { rows, columns, .. } => rows.saturating_mul(*columns),
            Spec::Polar { count, .. } | Spec::Path { count, .. } => *count,
        }
    }
    /// Kaynaktan sonraki öğelerin dönüşümleri.
    pub fn places(&self, path: Option<&Entity>) -> Result<Vec<Affine>, Fault> {
        if self.count() < 2 || self.count() > ARRAY {
            return Err(Fault::Invalid);
        }
        match self {
            Spec::Rect { rows, columns, u, v } => {
                finite(&[u[0], u[1], v[0], v[1]])?;
                let at = |k: usize| {
                    let (c, r) = ((k % columns) as f64, (k / columns) as f64);
                    Affine::translate(u[0] * c + v[0] * r, u[1] * c + v[1] * r)
                };
                Ok((1..rows * columns).map(at).collect())
            }
            Spec::Polar { c, count, step, rotate } => {
                finite(&[c[0], c[1], *step])?;
                let at = |k: usize| {
                    let t = crate::request::about(*c, Affine::rotate(step * k as f64));
                    if *rotate {
                        t
                    } else {
                        // yalnız yeri döner: merkezden uzaklığı çağıran bilir
                        Affine { a: f64::NAN, ..t }
                    }
                };
                Ok((1..*count).map(at).collect())
            }
            Spec::Path { count, spacing, align } => {
                let w = Walk::of(path.ok_or(Fault::Nothing)?).ok_or(Fault::Unsupported)?;
                let total = w.length();
                let step = spacing.unwrap_or(total / if w.closed { *count } else { count - 1 } as f64);
                finite(&[step])?;
                if step <= 0.0 {
                    return Err(Fault::Invalid);
                }
                let (p, a) = w.at(0.0);
                let fits = (1..*count).take_while(|k| step * *k as f64 <= total * (1.0 + 1e-9));
                let at = |k: usize| {
                    let (q, b) = w.at(step * k as f64);
                    let r = if *align { Affine::rotate(to_degrees(b - a)) } else { Affine::IDENTITY };
                    Affine::translate(q[0], q[1]).then(&r).then(&Affine::translate(-p[0], -p[1]))
                };
                Ok(fits.map(at).collect())
            }
        }
    }
    /// Bütün dizi dönüştürüldüğünde kuralı.
    fn turned(&self, t: &Affine) -> Spec {
        let d = |p: P2| [t.a * p[0] + t.c * p[1], t.b * p[0] + t.d * p[1]];
        let mut s = self.clone();
        match &mut s {
            Spec::Rect { u, v, .. } => (*u, *v) = (d(*u), d(*v)),
            Spec::Polar { c, step, .. } => {
                *c = [t.x(c[0], c[1]), t.y(c[0], c[1])];
                if t.a * t.d - t.b * t.c < 0.0 {
                    *step = -*step;
                }
            }
            Spec::Path { spacing, .. } => *spacing = spacing.map(|s| s * t.scale()),
        }
        s
    }
    /// Kopyalar, öğe öğe.
    pub fn copies(&self, sources: &[Entity], path: Option<&Entity>) -> Result<Vec<Vec<Entity>>, Fault> {
        let places = self.places(path)?;
        if places.len().saturating_mul(sources.len()) > ARRAY {
            return Err(Fault::Invalid);
        }
        // dönmeyen kutupsal dizide öğe, kutusunun ortasıyla taşınır
        let middle = || {
            let mut d = pegax_model::Document::default();
            let b = sources.iter().fold(prims::EMPTY, |mut b, e| {
                let id = d.push(e);
                let q = prims::bounds(&prims::of(&d, id as usize));
                if q[0] <= q[2] {
                    prims::put(&mut b, [q[0], q[1]]);
                    prims::put(&mut b, [q[2], q[3]]);
                }
                b
            });
            [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
        };
        let turning = places.iter().all(|p| p.a.is_finite());
        let m = if turning { [0.0; 2] } else { middle() };
        let one = |k: usize, t: &Affine| {
            let t = if let (false, Spec::Polar { c, step, .. }) = (turning, self) {
                let t = crate::request::about(*c, Affine::rotate(step * (k + 1) as f64));
                Affine::translate(t.x(m[0], m[1]) - m[0], t.y(m[0], m[1]) - m[1])
            } else {
                *t
            };
            sources
                .iter()
                .map(|e| {
                    let mut e = e.clone();
                    e.flags &= !FLAG_LOCKED;
                    transform(&mut e, &t).then_some(e).ok_or(Fault::Unsupported)
                })
                .collect()
        };
        places.iter().enumerate().map(|(k, t)| one(k, t)).collect()
    }
}

/// Yol boyunca yer ve doğrultu.
struct Walk {
    track: Option<Track>,
    /// yay boyu, yer, doğrultu
    smooth: Vec<(f64, P2, f64)>,
    closed: bool,
}
impl Walk {
    fn of(e: &Entity) -> Option<Walk> {
        let mut e = e.clone();
        if !flatten(&mut e) {
            return None;
        }
        if let Some(t) = Track::of(&e) {
            return Some(Walk { closed: t.closed, track: Some(t), smooth: vec![] });
        }
        let s = Smooth::of(&e)?;
        let mut l = 0.0;
        let mut last: Option<P2> = None;
        let each = s.samples(0.002).into_iter().map(|(u, p)| {
            l += last.map_or(0.0, |q| prims::dist(p, q));
            last = Some(p);
            let d = s.derivatives(u).1;
            (l, p, atan2(d[1], d[0]))
        });
        Some(Walk { smooth: each.collect(), closed: s.closed(), track: None })
    }
    fn length(&self) -> f64 {
        self.track.as_ref().map_or_else(|| self.smooth.last().map_or(0.0, |l| l.0), Track::length)
    }
    fn at(&self, s: f64) -> (P2, f64) {
        if let Some(t) = &self.track {
            let mut left = s;
            for (k, e) in t.els.iter().enumerate() {
                let l = e.length();
                if left <= l || k + 1 == t.els.len() {
                    let u = (left / l).min(1.0);
                    let d = crate::request::heading(e, u);
                    return (e.at(u), atan2(d[1], d[0]));
                }
                left -= l;
            }
        }
        let k = self.smooth.partition_point(|p| p.0 < s).clamp(1, self.smooth.len() - 1);
        let (a, b) = (self.smooth[k - 1], self.smooth[k]);
        let u = if b.0 > a.0 { ((s - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
        (prims::lerp(a.1, b.1, u), if u < 0.5 { a.2 } else { b.2 })
    }
}

/// Kapalı nesnenin halkası.
pub(crate) fn ring(e: &Entity) -> Option<Vec<P2>> {
    let mut e = e.clone();
    if !flatten(&mut e) {
        return None;
    }
    if let Some(t) = Track::of(&e) {
        let mut v = vec![];
        t.els.iter().for_each(|e| flat(e, &mut v));
        return (t.closed && v.len() > 2).then_some(v);
    }
    let s = Smooth::of(&e).filter(Smooth::closed)?;
    let mut v: Vec<P2> = s.samples(0.05).into_iter().map(|p| p.1).collect();
    v.pop();
    Some(v)
}

/// Taramanın kaynaklarından sıfırdan üretilmiş hali.
fn fill(like: &Entity, sources: &[Entity], seed: Option<P2>) -> Result<Entity, Vec<P2>> {
    let loops: Vec<Vec<P2>> = match seed {
        None => sources.iter().map(ring).collect::<Option<_>>().ok_or(vec![])?,
        Some(p) => {
            let mut d = pegax_model::Document::default();
            sources.iter().for_each(|e| {
                d.push(e);
            });
            let list = (0..sources.len()).flat_map(|k| curves(&d, k as u32));
            trace(&list.collect::<Vec<_>>(), p)?.loops
        }
    };
    Ok(filled(like, &loops))
}
pub(crate) fn curves(d: &pegax_model::Document, id: u32) -> Vec<(u32, prims::El)> {
    let of = |p| if let prims::Prim::Curve { el, .. } = p { Some((id, el)) } else { None };
    prims::of(d, id as usize).into_iter().filter_map(of).collect()
}
fn filled(like: &Entity, loops: &[Vec<P2>]) -> Entity {
    let mut e = like.clone();
    let mut h = e.hatch.take().unwrap_or_default();
    h.loops = loops.iter().map(|l| l.as_flattened().to_vec()).collect();
    // 92: 1 dış sınır, 2 çoklu çizgi
    h.loop_flags = (0..loops.len()).map(|k| if k == 0 { 3 } else { 2 }).collect();
    (e.outline, e.hatch) = (None, Some(h));
    e
}
/// Boş tarama nesnesi.
pub fn hatch(style: &Fill, z: f64) -> Entity {
    let mut e = Entity::new(Kind::Hatch, vec![z], vec![]);
    let mut h = Hatch::default();
    style.apply(&mut h);
    e.hatch = Some(h);
    e
}

/// Bir adımın birikimi: silinenler, eklenenler (sıraları `first`'ten sonraki kimlik) ve bağlar.
pub(crate) struct Flow {
    pub first: u32,
    pub removed: Vec<u32>,
    pub list: Vec<Entity>,
    pub links: Vec<(usize, crate::Link)>,
    pub fills: Vec<(usize, Bound)>,
    pub series: Vec<Series>,
    /// yeniden üretilen etiket ve taramalar: eski kimlik, yeni sıra
    pub grown: Vec<(u32, usize)>,
    pub broken: usize,
    pub notes: Vec<(usize, crate::Note)>,
    /// notların içerikleri: adı, tabanı, nesneleri
    pub blocks: Vec<(String, P2, Vec<Entity>)>,
    /// değişen kullanıcı blokları
    pub defs: Vec<crate::BlockDef>,
}
impl Flow {
    pub fn new(first: u32, removed: Vec<u32>, list: Vec<Entity>) -> Flow {
        Flow {
            first,
            removed,
            list,
            links: vec![],
            fills: vec![],
            series: vec![],
            grown: vec![],
            broken: 0,
            notes: vec![],
            blocks: vec![],
            defs: vec![],
        }
    }
}

impl Editor {
    /// Yaşayan bağlı taramalar.
    pub fn fills(&self) -> BTreeMap<u32, &Bound> {
        self.fills.iter().filter(|(k, b)| self.alive(**k) && b.sources.iter().all(|i| self.alive(*i))).map(|(k, b)| (*k, b)).collect()
    }
    /// Yaşayan diziler.
    pub fn series(&self) -> impl Iterator<Item = &Series> {
        self.series.iter().filter(|s| s.all().all(|i| self.alive(i)))
    }
    pub fn series_of(&self, id: u32) -> Option<&Series> {
        self.series().find(|s| s.members().any(|i| i == id))
    }
    /// Bağlı taramanın kaynağından sıfırdan üretilmiş hali.
    pub fn refilled(&self, id: u32) -> Option<Entity> {
        let b = self.fills.get(&id)?;
        let list = b.sources.iter().map(|i| self.entity(*i).ok()).collect::<Option<Vec<_>>>()?;
        fill(&self.entity(id).ok()?, &list, b.seed).ok()
    }
    /// Tıklanan yeri çevreleyen sınır; yoksa boşluğun uçları.
    pub(crate) fn boundary(&mut self, p: P2, area: &prims::Box4, visible: &[bool]) -> Result<(Vec<Vec<P2>>, Bound), Vec<P2>> {
        let ids = self.near(area, visible);
        let ids = ids.into_iter().filter(|i| {
            !matches!(
                self.doc.entities.get(*i as usize).kind(),
                Kind::Hatch | Kind::Text | Kind::MText | Kind::Attrib | Kind::Dimension | Kind::Ray | Kind::Leader
            )
        });
        let list: Vec<_> = ids.flat_map(|i| curves(&self.doc, i)).take(200_000).collect();
        let t = trace(&list, p)?;
        // her kaynak tek başına kapalı ve halka sayısı kaynak sayısıysa ağ gerekmez
        let rings = t.used.iter().map(|i| self.entity(*i).ok().as_ref().and_then(ring)).collect::<Option<Vec<_>>>();
        let whole = rings.is_some_and(|r| {
            let area = |v: &Vec<P2>| Track { els: closed(v), closed: true, ..Default::default() }.area().abs();
            let mut a: Vec<f64> = r.iter().map(area).collect();
            let mut b: Vec<f64> = t.loops.iter().map(area).collect();
            a.sort_by(f64::total_cmp);
            b.sort_by(f64::total_cmp);
            a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a - b).abs() <= 1e-3 * a)
        });
        let bound = Bound { sources: t.used, seed: (!whole).then_some(p) };
        // halkalardan üretilince dış sınır önce gelmeyebilir; çift–tek kuralı sıraya bakmaz
        Ok((t.loops, bound))
    }
    /// Sınırından üretilmiş tarama.
    pub(crate) fn fill_from(&self, style: &Fill, b: &Bound) -> Result<Entity, Fault> {
        let list = b.sources.iter().map(|i| self.entity(*i)).collect::<Result<Vec<_>, _>>()?;
        let z = list.first().map_or(0.0, |e| Track::of(e).map_or(0.0, |t| t.z[0]));
        fill(&hatch(style, z), &list, b.seed).map_err(|_| Fault::Unsupported)
    }

    pub(crate) fn found(&self, f: &Flow, id: u32) -> Option<Entity> {
        if id >= f.first {
            f.list.get((id - f.first) as usize).cloned()
        } else {
            self.entity(id).ok()
        }
    }
    /// `gone` silinirken bağlı etiketler.
    fn follow_labels(&self, f: &mut Flow, gone: &[u32], bind: Bind) -> Result<(), Fault> {
        let made = self.follow(gone, &f.list, f.first, bind).ok_or(Fault::Derived)?;
        for (k, l, e) in made.given {
            f.list[k] = e;
            f.links.push((k, l));
        }
        // bu adımda zaten yenilenmiş etiketin kaynağı da yenilendi
        for (_, l) in &mut f.links {
            if let Bind::Follow { heirs, .. } = bind {
                if let Some(h) = heirs.iter().find(|h| h.0 == l.source && gone.contains(&h.0)) {
                    l.source = f.first + h.1 as u32;
                }
            }
        }
        for (e, l, old) in made.added {
            f.grown.push((old, f.list.len()));
            if let Some(l) = l {
                f.links.push((f.list.len(), l));
            }
            f.list.push(e);
        }
        f.removed.extend(made.removed);
        f.broken += made.broken;
        Ok(())
    }
    /// `gone` silinirken bağlı taramalar.
    fn follow_fills(&self, f: &mut Flow, gone: &[u32], bind: Bind) {
        if self.fills.is_empty() {
            return;
        }
        if let Bind::Copy(pairs, turn) = bind {
            let of: BTreeMap<u32, usize> = pairs.iter().copied().collect();
            for (id, b) in self.fills().into_iter().filter(|b| of.contains_key(&b.0)) {
                let k = of[&id];
                let Some(sources) = b.sources.iter().map(|s| Some(f.first + *of.get(s)? as u32)).collect::<Option<Vec<_>>>() else {
                    continue;
                };
                let seed = b.seed.map(|p| [turn.x(p[0], p[1]), turn.y(p[0], p[1])]);
                f.fills.push((k, Bound { sources, seed }));
            }
            return;
        }
        let gone: BTreeSet<u32> = gone.iter().copied().collect();
        let (heirs, turn) = if let Bind::Follow { heirs, turn } = bind { (heirs, turn) } else { (&[][..], None) };
        let heir: BTreeMap<u32, usize> = heirs.iter().copied().collect();
        for (id, b) in self.fills() {
            let (own, touched) = (gone.contains(&id), b.sources.iter().any(|s| gone.contains(s)));
            if !own && (!touched || f.removed.contains(&id) && !gone.contains(&id)) {
                continue;
            }
            if own && !heir.contains_key(&id) {
                continue;
            }
            let sources: Option<Vec<u32>> =
                b.sources.iter().map(|s| if gone.contains(s) { heir.get(s).map(|k| f.first + *k as u32) } else { Some(*s) }).collect();
            let own = heir.get(&id).copied().filter(|_| own);
            let like = own.map_or_else(|| self.entity(id).ok(), |k| Some(f.list[k].clone()));
            let (Some(like), Some(sources)) = (like, sources) else {
                f.broken += 1;
                continue;
            };
            if !touched {
                // yalnız taramanın kendisi değişti: sınırı aynıysa bağı kalır
                let same = |a: &Entity| a.hatch.as_ref().map(|h| h.loops.clone());
                if self.entity(id).ok().as_ref().and_then(same) == same(&like) {
                    f.fills.extend(own.map(|k| (k, Bound { sources, seed: b.seed })));
                } else {
                    f.broken += 1;
                }
                continue;
            }
            let list = sources.iter().map(|s| self.found(f, *s)).collect::<Option<Vec<_>>>();
            let moved = b.seed.zip(turn).map(|(p, t)| [t.x(p[0], p[1]), t.y(p[0], p[1])]);
            // tohum kaynaklarla birlikte taşınır; yalnız biri taşındıysa yerinde kalır
            let seeds: Vec<Option<P2>> = match b.seed {
                None => vec![None],
                Some(p) => moved.into_iter().chain([p]).map(Some).collect(),
            };
            let made = list.and_then(|l| seeds.into_iter().find_map(|s| fill(&like, &l, s).ok().map(|e| (e, s))));
            match (made, own) {
                (Some((e, seed)), Some(k)) => {
                    f.list[k] = e;
                    f.fills.push((k, Bound { sources, seed }));
                }
                (Some((e, seed)), None) => {
                    f.removed.push(id);
                    f.grown.push((id, f.list.len()));
                    f.fills.push((f.list.len(), Bound { sources, seed }));
                    f.list.push(e);
                }
                (None, _) => f.broken += 1,
            }
        }
    }
    /// Diziler; yeniden üretilen kopyaların eskileri ve yerlerine gelenler döner.
    fn follow_series(&self, f: &mut Flow, gone: &[u32], bind: Bind) -> (Vec<u32>, Vec<(u32, usize)>) {
        let (mut old, mut next) = (vec![], vec![]);
        if self.series.is_empty() {
            return (old, next);
        }
        if let Bind::Copy(pairs, turn) = bind {
            let of: BTreeMap<u32, usize> = pairs.iter().copied().collect();
            let made: Vec<Series> = self
                .series()
                .filter(|s| s.members().all(|i| of.contains_key(&i)))
                .filter_map(|s| {
                    let mut n = s.mapped(|i| of.get(&i).map(|k| f.first + *k as u32))?;
                    n.spec = s.spec.turned(turn);
                    Some(n)
                })
                .collect();
            f.series.extend(made);
            return (old, next);
        }
        let gone: BTreeSet<u32> = gone.iter().copied().collect();
        let (heirs, turn) = if let Bind::Follow { heirs, turn } = bind { (heirs, turn) } else { (&[][..], None) };
        let heir: BTreeMap<u32, usize> = heirs.iter().copied().collect();
        let now = |f: &Flow, i: u32| if gone.contains(&i) { heir.get(&i).map(|k| f.first + *k as u32) } else { Some(i) };
        let touched: Vec<Series> = self.series().filter(|s| s.all().any(|i| gone.contains(&i))).cloned().collect();
        for s in touched {
            let lost = s.members().filter(|i| gone.contains(i)).count();
            let whole = lost == s.members().count();
            if whole && s.members().all(|i| !heir.contains_key(&i)) {
                continue;
            }
            // bütün dizi değişti (taşındı ya da katmanı değişti)
            if whole {
                if let Some(mut n) = s.mapped(|i| now(f, i)) {
                    if s.path.is_none_or(|p| gone.contains(&p)) || turn.is_none() {
                        n.spec = turn.map_or(s.spec.clone(), |t| s.spec.turned(t));
                        f.series.push(n);
                        continue;
                    }
                }
            }
            let sources = s.sources.iter().map(|i| now(f, *i)).collect::<Option<Vec<u32>>>();
            let path = s.path.map(|p| now(f, p));
            let copied = s.copies.iter().flatten().any(|i| gone.contains(i));
            let (Some(sources), false, false) = (sources, copied, path == Some(None)) else {
                f.broken += 1;
                continue;
            };
            let path = path.flatten();
            let list = sources.iter().map(|i| self.found(f, *i)).collect::<Option<Vec<_>>>();
            let along = path.and_then(|p| self.found(f, p));
            let Some(copies) = list.and_then(|l| s.spec.copies(&l, along.as_ref()).ok()) else {
                f.broken += 1;
                continue;
            };
            let mut ids = vec![];
            for (k, c) in copies.into_iter().enumerate() {
                let at = f.list.len();
                next.extend((0..c.len()).filter_map(|j| Some((*s.copies.get(k)?.get(j)?, at + j))));
                ids.push((0..c.len()).map(|j| f.first + (at + j) as u32).collect());
                f.list.extend(c);
            }
            old.extend(s.copies.iter().flatten());
            f.removed.extend(s.copies.iter().flatten());
            f.series.push(Series { sources, path, spec: s.spec, copies: ids });
        }
        (old, next)
    }
    /// Etiket, tarama ve diziler: önce kullanıcının değiştirdiklerine, sonra yeniden üretilen dizi öğelerine bağlı olanlar.
    pub(crate) fn follow_all(&self, f: &mut Flow, bind: Bind) -> Result<(), Fault> {
        if let Bind::Renew(_) = bind {
            // kaynaklar aynı kaldı: yalnız kendileri yenilendi
            return Ok(());
        }
        let mut gone = f.removed.clone();
        self.follow_labels(f, &gone, bind)?;
        self.follow_fills(f, &gone, bind);
        // yeniden üretilen etiket ve tarama da dizinin kaynağı olabilir
        let mut heirs: Vec<(u32, usize)> = if let Bind::Follow { heirs, .. } = bind { heirs.to_vec() } else { vec![] };
        heirs.append(&mut f.grown);
        let turn = if let Bind::Follow { turn, .. } = bind { turn } else { None };
        gone.clone_from(&f.removed);
        let again = Bind::Follow { heirs: &heirs, turn };
        let (old, next) = self.follow_series(f, &gone, if matches!(bind, Bind::Follow { .. }) { again } else { bind });
        if !old.is_empty() {
            let bind = Bind::Follow { heirs: &next, turn: None };
            self.follow_labels(f, &old, bind)?;
            self.follow_fills(f, &old, bind);
        }
        let mut last: BTreeMap<u32, usize> = heirs.into_iter().chain(next).collect();
        last.extend(f.grown.iter().copied());
        let gone = f.removed.clone();
        self.follow_notes(f, &gone, &last, bind);
        Ok(())
    }
}

pub(crate) fn closed(v: &[P2]) -> Vec<prims::El> {
    (0..v.len()).map(|i| prims::El::Seg(v[i], v[(i + 1) % v.len()])).collect()
}
