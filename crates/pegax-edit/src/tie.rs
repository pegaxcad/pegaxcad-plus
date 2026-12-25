//! Notların kaynağa bağı: kaynak değişince not aynı adımda yeniden üretilir, kaynak yok olursa not kalır ve işaretlenir. Bağlar
//! nesnenin kimliğine yazılır; kimlikler değişmediği için geri alma ayrıca bir şey saklamaz (bkz. [`crate::link`]).

use crate::link::{first_line, Bind};
use crate::note::{self, placement, At, Data, DimStyle, Note, Shape, Sign, Tie};
use crate::prims::{self, dist, P2, P3};
use crate::request::vertices;
use crate::track::Track;
use crate::{flatten, transform, Editor, Fault, Flow};
use pegax_geom::math::{atan2, cos, sin, to_degrees, to_radians};
use pegax_geom::Affine;
use pegax_model::{Entity, Kind};
use std::collections::{BTreeMap, BTreeSet};

/// Adsız not bloklarının önü.
pub const PREFIX: &str = "*N";

fn track(e: &Entity) -> Option<Track> {
    crate::ops::to_track(e)
}
/// Bağın gösterdiği yer. `old`: noktanın önceki yeri; köşe sayısı değişmişse en yakın köşe alınır.
pub(crate) fn locate(e: &Entity, at: At, count: Option<usize>, old: P2) -> Option<(P3, At)> {
    let v = vertices(e);
    let near = |k: usize| match count {
        Some(n) if n != v.len() => (0..v.len()).min_by(|a, b| dist([v[*a][0], v[*a][1]], old).total_cmp(&dist([v[*b][0], v[*b][1]], old))),
        _ => Some(k),
    };
    let flat = |p: P2, z: f64| [p[0], p[1], z];
    Some(match at {
        At::Insert => (*v.first()?, at),
        At::Vertex(k) if e.kind == Kind::Arc => {
            let t = track(e)?;
            (flat(t.els[0].at(if k == 0 { 0.0 } else { 1.0 }), e.f[2]), at)
        }
        At::Vertex(k) => {
            let k = near(k)?;
            (*v.get(k)?, At::Vertex(k))
        }
        At::Mid(k) => {
            let t = track(e)?;
            let k = match count {
                Some(n) if n != v.len() => {
                    (0..t.els.len()).min_by(|a, b| dist(t.els[*a].at(0.5), old).total_cmp(&dist(t.els[*b].at(0.5), old)))?
                }
                _ => k,
            };
            (flat(t.els.get(k)?.at(0.5), t.z_at(k as f64 + 0.5)), At::Mid(k))
        }
        At::On(u) => {
            let t = track(e)?;
            let u = if count.is_some_and(|n| n != v.len()) { t.nearest(old).0 } else { u };
            let k = (u as usize).min(t.els.len() - 1);
            (flat(t.els[k].at(u - k as f64), t.z_at(u)), At::On(u))
        }
        At::Center if matches!(e.kind, Kind::Circle | Kind::Arc | Kind::Ellipse) => ([e.f[0], e.f[1], e.f[2]], at),
        At::Center => {
            let t = track(e).filter(|t| t.closed)?;
            (flat(crate::centroid(&crate::select::outline(&t)), t.z[0]), at)
        }
        At::Angle(d) if matches!(e.kind, Kind::Circle | Kind::Arc) => {
            let (r, a) = (e.f[3], to_radians(d));
            ([e.f[0] + r * cos(a), e.f[1] + r * sin(a), e.f[2]], at)
        }
        At::Angle(_) => return None,
    })
}
/// Nesnenin `p`'deki yeri; `tol` içinde değilse yok.
pub(crate) fn seat(e: &Entity, p: P2, tol: f64) -> Option<At> {
    let near = |q: P2| dist(p, q) <= tol;
    if matches!(e.kind, Kind::Point | Kind::Text | Kind::MText | Kind::Attrib | Kind::Insert) {
        return vertices(e).first().filter(|v| near([v[0], v[1]])).map(|_| At::Insert);
    }
    if matches!(e.kind, Kind::Circle | Kind::Arc) && near([e.f[0], e.f[1]]) {
        return Some(At::Center);
    }
    let t = track(e)?;
    if e.kind == Kind::Circle {
        return near(t.els[0].at(t.els[0].nearest(p))).then(|| At::Angle(to_degrees(atan2(p[1] - e.f[1], p[0] - e.f[0]))));
    }
    let n = t.els.len();
    let ends = (0..n + !t.closed as usize).map(|k| if k < n { t.els[k].at(0.0) } else { t.els[n - 1].at(1.0) });
    if let Some(k) = ends.clone().position(near) {
        return Some(At::Vertex(k));
    }
    if let Some(k) = t.els.iter().position(|e| near(e.at(0.5))) {
        return Some(At::Mid(k));
    }
    let (u, d) = t.nearest(p);
    (d <= tol).then_some(At::On(u))
}

/// Yerleşimin dönüşümü (blok tabanı kendi noktası).
fn seating(e: &Entity) -> Affine {
    let f = &e.f;
    Affine::translate(f[0], f[1]).then(&Affine::rotate(f[6])).then(&Affine::scaling(f[3], f[4]))
}
fn apply(t: &Affine, p: P2) -> P2 {
    [t.x(p[0], p[1]), t.y(p[0], p[1])]
}

impl Editor {
    /// Yaşayan notlar.
    pub fn notes(&self) -> BTreeMap<u32, &Note> {
        self.notes.iter().filter(|n| self.alive(*n.0)).map(|n| (*n.0, n.1)).collect()
    }
    pub fn note(&self, id: u32) -> Option<&Note> {
        self.notes.get(&id).filter(|_| self.alive(id))
    }
    pub fn dim_style(&self, name: &str) -> DimStyle {
        let list = &self.tables.dims;
        let plain = || DimStyle { scale: self.drawing_scale(), ..Default::default() };
        list.iter().find(|s| s.name == name).or(list.first()).cloned().unwrap_or_else(plain)
    }

    /// `p`'deki nesne ve oradaki yeri: köşe, orta ve merkez, çizginin herhangi bir yerinden önce gelir.
    pub(crate) fn tie_at(&mut self, p: P2) -> Option<Tie> {
        let tol = 1e-6 * p[0].abs().max(p[1].abs()).max(1.0) * 1e-3;
        let tol = tol.max(1e-6);
        let ids = self.near(&[p[0] - tol, p[1] - tol, p[0] + tol, p[1] + tol], &[]);
        let ids = ids.into_iter().filter(|i| !self.notes.contains_key(i) && self.doc.entities.get(*i as usize).tag().is_none());
        let list = ids.filter_map(|i| Some(Tie { source: i, at: seat(&self.entity(i).ok()?, p, tol)? }));
        list.min_by_key(|t| match t.at {
            At::Insert => 0,
            At::Vertex(_) => 1,
            At::Center | At::Mid(_) => 2,
            _ => 3,
        })
    }

    /// Bağların gösterdiği yerler, kotlar ve tablo verisi.
    pub(crate) fn settle(&self, n: &mut Note, find: &dyn Fn(u32) -> Option<Entity>, counts: &BTreeMap<u32, usize>) {
        n.ties.resize(n.points.len(), None);
        n.levels.resize(n.points.len(), None);
        let mut lost = false;
        for k in 0..n.points.len() {
            let Some(t) = n.ties[k] else { continue };
            match find(t.source).and_then(|e| Some((locate(&e, t.at, counts.get(&t.source).copied(), n.points[k])?, e))) {
                Some(((p, at), e)) => {
                    n.points[k] = [p[0], p[1]];
                    // kotu bilinmeyen nokta 0'da sayılmaz
                    let known = !p[2].is_nan() && (p[2] != 0.0 || e.kind == Kind::Point && !e.f[2].is_nan());
                    n.levels[k] = known.then_some(p[2]);
                    n.ties[k] = Some(Tie { at, ..t });
                }
                None => {
                    n.ties[k] = None;
                    lost = true;
                }
            }
        }
        n.broken |= lost;
        if let Shape::Symbol { sign: Sign::Level | Sign::Slope, .. } = n.shape {
            // nesnede kot yoksa arazi yüzeyinden
            for k in 0..n.points.len() {
                let from = n.levels[k].filter(|_| n.ties[k].is_some());
                n.levels[k] = from.or_else(|| self.outside.level.as_ref().and_then(|f| f(n.points[k]))).or(n.levels[k]);
            }
        }
        let height = n.height.unwrap_or(1.0);
        if let Shape::Table { cells, widths, data: Some(d), .. } = &mut n.shape {
            let list: Vec<Entity> = n.uses.iter().filter_map(|i| find(*i)).collect();
            let head = cells.first().cloned();
            let made = match d {
                Data::Named { name } => self.outside.tables.get(name).cloned(),
                d => (!list.is_empty()).then(|| self.tabulate(d, &list, &n.uses, head)),
            };
            if let Some(rows) = made {
                let columns = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                if widths.len() != columns {
                    *widths = fit(&rows, height);
                }
                *cells = rows;
            }
        }
    }
    /// Tablonun satırları. Başlık daha önce yazılmışsa kalır.
    fn tabulate(&self, d: &Data, list: &[Entity], ids: &[u32], head: Option<Vec<String>>) -> Vec<Vec<String>> {
        let num = |v: f64, d: usize| if v.is_nan() { String::new() } else { format!("{v:.d$}") };
        let mut rows = vec![];
        match d {
            Data::Points => {
                for e in list {
                    if e.kind == Kind::Point {
                        let name = e.s.first().cloned().flatten().unwrap_or_default();
                        rows.push(vec![name, num(e.f[0], 3), num(e.f[1], 3), num(e.f[2], 3)]);
                    }
                }
            }
            Data::Corners => {
                for t in list.iter().filter_map(track) {
                    let v: Vec<P2> = t.els.iter().map(|e| e.at(0.0)).chain((!t.closed).then(|| t.els[t.els.len() - 1].at(1.0))).collect();
                    for (k, p) in v.iter().enumerate() {
                        let l = t.els.get(k).map_or(String::new(), |e| num(e.length(), 2));
                        rows.push(vec![(k + 1).to_string(), num(p[0], 3), num(p[1], 3), l]);
                    }
                }
            }
            Data::Attributes => {
                let mut names: Vec<String> = vec![];
                let mut all = vec![];
                for id in ids.iter().filter(|i| self.alive(**i)) {
                    let a = self.attributes(*id);
                    for (_, name, _) in &a {
                        if !names.contains(name) {
                            names.push(name.clone());
                        }
                    }
                    all.push(a);
                }
                for a in &all {
                    let of = |n: &String| a.iter().find(|a| a.1 == *n).map_or(String::new(), |a| a.2.clone());
                    rows.push(names.iter().map(of).collect());
                }
                let mut out = vec![names];
                out.append(&mut rows);
                return out;
            }
            Data::Named { .. } => {}
        }
        rows.insert(0, head.filter(|h| h.len() == 4).unwrap_or_else(|| ["No", "Y (m)", "X (m)", "Z (m)"].map(str::to_owned).to_vec()));
        rows
    }

    /// Notun nesnesi ve gerekiyorsa bloğunun içeriği. Çizilemiyorsa (kotu yok, doğrular koşut) `None`.
    fn draw(&self, n: &Note, like: &Entity, find: &dyn Fn(u32) -> Option<Entity>) -> Option<(Entity, Option<Vec<Entity>>)> {
        match &n.shape {
            Shape::Field { form } => {
                let mut e = like.clone();
                let source = n.ties.iter().flatten().next().and_then(|t| find(t.source));
                let t = source.as_ref().and_then(track);
                let empty = Entity::new(Kind::Other, vec![], vec![]);
                let facts = crate::link::Facts {
                    source: source.as_ref().unwrap_or(&empty),
                    track: t.as_ref(),
                    edge: None,
                    name: None,
                    outside: &self.outside,
                    digits: 2,
                };
                e.s = vec![Some(crate::link::fill(form, &facts))];
                Some((e, None))
            }
            Shape::Pin { d } => {
                let mut e = like.clone();
                let p = n.points[0];
                (e.f[0], e.f[1]) = (p[0] + d[0], p[1] + d[1]);
                Some((e, None))
            }
            _ => {
                let name = n.ties.first().copied().flatten().and_then(|t| find(t.source)).and_then(|e| match e.kind {
                    Kind::Point => e.s.first().cloned().flatten(),
                    _ => None,
                });
                let list = note::content(n, &self.dim_style(&n.style), &self.outside, name.as_deref())?;
                let p = n.points[0];
                Some((placement(like, String::new(), [p[0], p[1], 0.0]), Some(list)))
            }
        }
    }
    /// Notu nesneye çevirir ve akışa koyar. `at`: `list` içindeki yeri; yoksa sona eklenir. İçerik `old`'unkiyle aynıysa blok yenilenmez.
    fn stage(&self, f: &mut Flow, n: Note, like: &Entity, at: Option<usize>, old: Option<&str>) -> Option<usize> {
        let made = {
            let find = |i: u32| self.found(f, i);
            self.draw(&n, like, &find)
        };
        let (mut e, content) = made?;
        if let Some(list) = content {
            let p = n.points[0];
            let same = old.and_then(|o| self.doc.block(o)).is_some_and(|b| b.base == p && self.block_content(b) == list);
            let name = match old {
                Some(o) if same => o.to_owned(),
                _ => {
                    let mut k = self.doc.blocks().len() + f.blocks.len();
                    let taken = |n: &str| self.doc.blocks().iter().rev().take(4096).any(|b| b.name == n);
                    while taken(&format!("{PREFIX}{k}")) {
                        k += 1;
                    }
                    let name = format!("{PREFIX}{k}");
                    f.blocks.push((name.clone(), p, list));
                    name
                }
            };
            e.s = vec![Some(name)];
        }
        let k = at.unwrap_or(f.list.len());
        if k == f.list.len() {
            f.list.push(e);
        } else {
            f.list[k] = e;
        }
        f.notes.push((k, n));
        Some(k)
    }
    pub(crate) fn block_content(&self, b: &pegax_model::Block) -> Vec<Entity> {
        b.entities.clone().map(|i| Entity::of(&self.doc, &self.doc.block_entities.get(i as usize))).collect()
    }

    /// `gone` silinirken notlar. `next`: silinen → `f.list` içindeki yeni hali.
    pub(crate) fn follow_notes(&self, f: &mut Flow, gone: &[u32], next: &BTreeMap<u32, usize>, bind: Bind) {
        if self.notes.is_empty() {
            return;
        }
        if let Bind::Copy(pairs, turn) = bind {
            let of: BTreeMap<u32, usize> = pairs.iter().copied().collect();
            for (id, k) in pairs {
                let Some(old) = self.note(*id) else { continue };
                let mut n = old.clone();
                n.points.iter_mut().for_each(|p| *p = apply(turn, *p));
                n.ties.iter_mut().for_each(|t| *t = t.and_then(|t| Some(Tie { source: f.first + *of.get(&t.source)? as u32, ..t })));
                n.uses = n.uses.iter().filter_map(|u| Some(f.first + *of.get(u)? as u32)).collect();
                turned(&mut n, turn);
                self.restage(f, n, *k, *id, &BTreeMap::new());
            }
            return;
        }
        let gone: BTreeSet<u32> = gone.iter().copied().collect();
        let turn = if let Bind::Follow { turn, .. } = bind { turn } else { None };
        for (id, old) in self.notes() {
            let own = gone.contains(&id);
            let touched = old.sources().any(|s| gone.contains(&s));
            if !own && !touched || own && !next.contains_key(&id) {
                continue;
            }
            let mut n = old.clone();
            let mut counts = BTreeMap::new();
            let mut lost = false;
            let heir = |s: u32, counts: &mut BTreeMap<u32, usize>| {
                if !gone.contains(&s) {
                    return Some(s);
                }
                let k = f.first + *next.get(&s)? as u32;
                if let Ok(e) = self.entity(s) {
                    counts.insert(k, vertices(&e).len());
                }
                Some(k)
            };
            for t in n.ties.iter_mut() {
                if let Some(x) = t {
                    match heir(x.source, &mut counts) {
                        Some(s) => x.source = s,
                        None => {
                            *t = None;
                            lost = true;
                        }
                    }
                }
            }
            let uses = n.uses.len();
            n.uses = n.uses.iter().filter_map(|s| heir(*s, &mut counts)).collect();
            lost |= n.uses.len() < uses;
            if lost && !own {
                f.broken += 1;
            }
            n.broken |= lost;
            if own {
                // notun kendisi değişti: bağsız noktaları onunla gider
                let k = next[&id];
                let (Ok(was), now) = (self.entity(id), f.list[k].clone()) else { continue };
                if let Shape::Field { form } = &n.shape {
                    // yazısı elle değişen alan düz yazı olur
                    if was.s != now.s && fill_differs(form, &now) {
                        continue;
                    }
                    self.restage(f, n, k, id, &counts);
                    continue;
                }
                if let Shape::Pin { d } = &mut n.shape {
                    // elle taşınan sembolün bağa uzaklığı değişir
                    if !touched {
                        *d = [now.f[0] - n.points[0][0], now.f[1] - n.points[0][1]];
                    }
                    self.restage(f, n, k, id, &counts);
                    continue;
                }
                if now.kind != Kind::Insert || now.s != was.s {
                    continue;
                }
                let Some(t) = seating(&was).inverse().map(|i| seating(&now).then(&i)) else { continue };
                let moved = [0, 1, 3, 4, 6].iter().any(|k| was.f[*k] != now.f[*k]);
                if moved {
                    // bağlı olanlar yerleşirken kaynağa döner
                    n.points.iter_mut().for_each(|p| *p = apply(&t, *p));
                    turned(&mut n, &t);
                }
                self.restage(f, n, k, id, &counts);
                continue;
            }
            // kaynağı değişti: yazının ve ölçü çizgisinin yeri ölçülen noktalarla gider
            let before = n.points.clone();
            {
                let find = |i: u32| self.found(f, i);
                self.settle(&mut n, &find, &counts);
            }
            let tied: Vec<usize> = (0..n.points.len()).filter(|k| old.ties.get(*k).copied().flatten().is_some()).collect();
            if !tied.is_empty() {
                let d = [0, 1].map(|c| tied.iter().map(|k| n.points[*k][c] - before[*k][c]).sum::<f64>() / tied.len() as f64);
                for k in (0..n.points.len()).filter(|k| !tied.contains(k)) {
                    n.points[k] = match turn {
                        Some(t) => apply(t, before[k]),
                        None => [before[k][0] + d[0], before[k][1] + d[1]],
                    };
                }
            }
            let Ok(like) = self.entity(id) else { continue };
            let block = like.s.first().cloned().flatten();
            let at = f.list.len();
            // öznitelikli blok bağlıysa öznitelikleri de birlikte gider
            let rest: Vec<u32> = self.group(&[id]).into_iter().filter(|i| *i != id).collect();
            if self.stage(f, n, &like, None, block.as_deref()).is_none() {
                f.broken += 1;
                continue;
            }
            let shift = [f.list[at].f[0] - like.f[0], f.list[at].f[1] - like.f[1]];
            f.removed.push(id);
            f.grown.push((id, at));
            for i in rest {
                if let Ok(mut e) = self.entity(i) {
                    transform(&mut e, &Affine::translate(shift[0], shift[1]));
                    f.removed.push(i);
                    f.grown.push((i, f.list.len()));
                    f.list.push(e);
                }
            }
        }
    }
    /// `f.list[k]`'deki notu yerinde yeniden üretir. Üretilemiyorsa nesne olduğu gibi kalır.
    fn restage(&self, f: &mut Flow, mut n: Note, k: usize, was: u32, counts: &BTreeMap<u32, usize>) {
        {
            let find = |i: u32| self.found(f, i);
            self.settle(&mut n, &find, counts);
        }
        let like = f.list[k].clone();
        let block = self.entity(was).ok().and_then(|e| e.s.first().cloned().flatten());
        if self.stage(f, n, &like, Some(k), block.as_deref()).is_none() {
            f.broken += 1;
        }
    }

    /// Yeni notlar, tek adımda. `like`: katmanı ve rengi.
    pub(crate) fn add_notes(&mut self, list: Vec<Note>, like: &Entity) -> Result<Vec<u32>, Fault> {
        self.put_notes(vec![], list.into_iter().map(|n| (n, like.clone())).collect())
    }
    /// `old`'un yerine geçen notlar (sırayla) ve yenileri.
    pub(crate) fn put_notes(&mut self, old: Vec<u32>, list: Vec<(Note, Entity)>) -> Result<Vec<u32>, Fault> {
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        let pairs: Vec<(u32, usize)> = old.iter().take(list.len()).enumerate().map(|(k, i)| (*i, k)).collect();
        for (mut n, like) in list {
            if !n.is_valid() {
                return Err(Fault::Invalid);
            }
            {
                let find = |i: u32| self.entity(i).ok();
                self.settle(&mut n, &find, &BTreeMap::new());
            }
            // kot bilinmiyorsa sembol çizilemez
            self.stage(&mut f, n, &like, None, None).ok_or(Fault::Unsupported)?;
        }
        let bind = if old.is_empty() { Bind::Break } else { Bind::Follow { heirs: &pairs, turn: None } };
        self.commit_flow(old, f, &[], bind)
    }

    /// Dışarıdan gelen değerler değişti: onlara dayanan not ve etiketler yenilenir. Değişiklik son adıma katılır; geri alınmış
    /// adım varken bir şey yapılmaz (eski hal kendi değerleriyle durur). Yenilenen sayısını verir.
    pub fn refresh(&mut self, outside: note::Outside) -> usize {
        self.outside = outside;
        if self.at != self.steps.len() {
            return 0;
        }
        self.renew(|_, _| true, |_, _| true, true)
    }
    /// Seçilen not ve etiketlerden içeriği değişenleri yeniden üretir. `quiet`: ayrı adım olmaz.
    pub(crate) fn renew(&mut self, notes: impl Fn(u32, &Note) -> bool, links: impl Fn(u32, &crate::Link) -> bool, quiet: bool) -> usize {
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        let mut old: Vec<u32> = vec![];
        for (id, n) in self.notes() {
            if self.on_locked_layer(id) || !notes(id, n) {
                continue;
            }
            let Ok(like) = self.entity(id) else { continue };
            let mut n = n.clone();
            {
                let find = |i: u32| self.entity(i).ok();
                self.settle(&mut n, &find, &BTreeMap::new());
            }
            let block = like.s.first().cloned().flatten();
            let (len, blocks) = (f.list.len(), f.blocks.len());
            if self.stage(&mut f, n, &like, None, block.as_deref()).is_none() {
                continue;
            }
            if f.list[len] == like && f.blocks.len() == blocks {
                f.list.truncate(len);
                f.notes.pop();
                continue;
            }
            old.push(id);
        }
        let mut given = vec![];
        for (id, l) in self.links() {
            if self.on_locked_layer(id) || !links(id, l) {
                continue;
            }
            let (Ok(now), Some(e)) = (self.entity(id), self.derived(id)) else { continue };
            if now != e {
                old.push(id);
                given.push((f.list.len(), l.clone()));
                f.list.push(e);
            }
        }
        f.links = given;
        let n = old.len();
        if n == 0 {
            return 0;
        }
        let pairs: Vec<(u32, usize)> = old.iter().enumerate().map(|(k, i)| (*i, k)).collect();
        let before = self.at;
        let (unlocking, unfrozen) = (std::mem::replace(&mut self.unlocking, true), std::mem::replace(&mut self.unfrozen, true));
        let made = self.commit_flow(old, f, &[], Bind::Renew(&pairs));
        (self.unlocking, self.unfrozen) = (unlocking, unfrozen);
        if made.is_err() {
            return 0;
        }
        if quiet && before > 0 {
            self.absorb();
        }
        n
    }

    /// Notun tutamakları: noktaları.
    pub(crate) fn note_grips(&self, id: u32) -> Option<Vec<P3>> {
        let n = self.note(id).filter(|n| n.owns_block())?;
        Some(n.points.iter().map(|p| [p[0], p[1], 0.0]).collect())
    }
    /// Notun `k`'inci noktasını taşır; bırakıldığı yerde nesne varsa ona bağlanır.
    pub(crate) fn drag_note(&mut self, id: u32, k: usize, to: P2) -> Result<Vec<u32>, Fault> {
        let mut n = self.note(id).cloned().ok_or(Fault::Nothing)?;
        let like = self.entity(id)?;
        if k >= n.points.len() {
            return Err(Fault::Nothing);
        }
        if self.locked(id) {
            return Err(Fault::Locked);
        }
        n.points[k] = to;
        n.ties.resize(n.points.len(), None);
        let free = matches!(n.shape, Shape::Leader { .. }) && k == 0 || n.is_dimension() && k + 1 == n.points.len();
        n.ties[k] = if free { None } else { self.tie_at(to) };
        n.broken = n.broken && n.ties.iter().take(n.points.len() - 1).any(Option::is_none);
        self.put_notes(vec![id], vec![(n, like)])
    }
    /// Nesneyi değiştirilebilir düz haline getirip kapalı kutusunu verir (yazıların çakışması için).
    pub(crate) fn text_area(&self, e: &Entity) -> Vec<P2> {
        let mut d = pegax_model::Document::default();
        d.push(e);
        prims::of(&d, 0).into_iter().find_map(|p| if let prims::Prim::Area(a) = p { Some(a) } else { None }).unwrap_or_default()
    }
}

/// Alanlı yazı elle değiştirilmiş: kalıbın doldurulmuş hali olamaz.
fn fill_differs(form: &str, now: &Entity) -> bool {
    let s = now.s.first().cloned().flatten().unwrap_or_default();
    // kalıbın değişmeyen parçaları sırayla geçmeli
    let mut rest = &s[..];
    let mut form = form;
    while let Some((before, after)) = form.split_once('{') {
        let Some(k) = rest.find(before) else { return true };
        rest = &rest[k + before.len()..];
        form = after.split_once('}').map_or("", |a| a.1);
    }
    !rest.ends_with(form)
}
/// Notun kendi açısı ve boyu dönüşümle değişir.
fn turned(n: &mut Note, t: &Affine) {
    let deg = to_degrees(atan2(t.b, t.a));
    let scale = (t.a * t.d - t.b * t.c).abs().sqrt();
    let mirrored = t.a * t.d - t.b * t.c < 0.0;
    match &mut n.shape {
        Shape::Linear { angle } => *angle = if mirrored { deg - *angle } else { *angle + deg }.rem_euclid(180.0),
        Shape::Symbol { angle, .. } if !mirrored => *angle += deg,
        Shape::Table { angle, .. } if !mirrored => *angle += deg,
        // aynada yayın başı ile sonu yer değiştirir
        Shape::ArcLength if mirrored => {
            n.points.swap(1, 2);
            n.ties.swap(1, 2);
        }
        _ => {}
    }
    sized(n, scale);
}
/// Notun boyu `k` katına çıkar.
pub(crate) fn sized(n: &mut Note, k: f64) {
    if (k - 1.0).abs() > 1e-12 {
        n.height = n.height.map(|h| h * k);
        if let Shape::Table { widths, .. } = &mut n.shape {
            widths.iter_mut().for_each(|w| *w *= k);
        }
    }
}
/// Sütunların yazıya yeten eni.
pub fn fit(rows: &[Vec<String>], h: f64) -> Vec<f64> {
    let n = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let shown = crate::table::evaluate(rows);
    (0..n).map(|c| shown.iter().filter_map(|r| r.get(c)).map(|s| note::width(s, h)).fold(2.0 * h, f64::max) + h).collect()
}
/// Yazının ilk satırı; etiketin adını veren nesne için.
pub(crate) fn name_of(e: &Entity) -> Option<String> {
    let mut e = e.clone();
    flatten(&mut e);
    first_line(&e)
}
