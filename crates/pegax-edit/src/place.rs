//! Etiketler: stille toplu yazma, yeni nesneyi kendiliğinden etiketleme ve çakışmasız yerleşim.

use crate::link::{derive, Bind, Link, Shows};
use crate::note::{LabelStyle, Tables, Target};
use crate::prims::{dist, inside, put, Box4, EMPTY, P2};
use crate::request::text;
use crate::{Editor, Fault, Flow, Track};
use pegax_model::{Entity, Kind};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Bir komutta en çok etiket.
const LABELS: usize = 500_000;

fn overlap(a: &Box4, b: &Box4) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}
fn box_of(v: &[P2]) -> Box4 {
    let mut b = EMPTY;
    v.iter().for_each(|p| put(&mut b, *p));
    b
}

/// Kutuların ızgarası.
struct Grid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<u32>>,
    boxes: Vec<Box4>,
}
impl Grid {
    fn new(cell: f64) -> Grid {
        Grid { cell, cells: HashMap::new(), boxes: vec![] }
    }
    fn span(&self, b: &Box4) -> impl Iterator<Item = (i64, i64)> {
        let k = |v: f64| (v / self.cell).floor() as i64;
        let (x0, y0, x1, y1) = (k(b[0]), k(b[1]), k(b[2]), k(b[3]));
        // çok uzun kutu ızgarayı doldurmaz
        let (x1, y1) = (x1.min(x0 + 200), y1.min(y0 + 200));
        (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
    }
    fn add(&mut self, b: Box4) -> u32 {
        let id = self.boxes.len() as u32;
        self.span(&b).for_each(|c| self.cells.entry(c).or_default().push(id));
        self.boxes.push(b);
        id
    }
    fn remove(&mut self, id: u32) {
        let b = self.boxes[id as usize];
        for c in self.span(&b) {
            if let Some(v) = self.cells.get_mut(&c) {
                v.retain(|i| *i != id);
            }
        }
    }
    /// Çakışanlar; `limit`'ten sonrasına bakılmaz.
    fn hits(&self, b: &Box4, limit: usize) -> Vec<u32> {
        let mut out: Vec<u32> = vec![];
        for c in self.span(b) {
            for i in self.cells.get(&c).into_iter().flatten() {
                if overlap(&self.boxes[*i as usize], b) && !out.contains(i) {
                    out.push(*i);
                    if out.len() >= limit {
                        return out;
                    }
                }
            }
        }
        out
    }
}

/// Yerleşimin sonucu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Decluttered {
    /// yerleştirilen etiket
    pub count: usize,
    /// elle taşınmış, yerinde bırakılan
    pub locked: usize,
    /// hiçbir yere sığmayan
    pub overlaps: usize,
}

impl Editor {
    pub fn tables(&self) -> &Tables {
        &self.tables
    }
    pub(crate) fn put_tables(&mut self, t: Tables) {
        if self.doc.styles != t.texts {
            self.doc.styles.clone_from(&t.texts);
            self.stale = true;
        }
        self.tables = t;
    }
    /// Biçem tablolarını değiştirir; o biçemi kullanan ölçü ve etiketler aynı adımda yenilenir.
    pub fn set_tables(&mut self, t: Tables) -> Result<usize, Fault> {
        let unique = |v: Vec<&str>| v.iter().map(|s| crate::fold(s)).collect::<BTreeSet<_>>().len() == v.len();
        let ok = t.dims.iter().all(crate::DimStyle::is_valid)
            && t.labels.iter().all(LabelStyle::is_valid)
            && unique(t.dims.iter().map(|s| &s.name[..]).collect())
            && unique(t.labels.iter().map(|s| &s.name[..]).collect())
            && unique(t.texts.iter().map(|s| &s.name[..]).collect())
            && t.texts.iter().all(|s| !s.name.trim().is_empty() && s.width.is_finite() && s.height.is_finite() && s.oblique.abs() < 80.0)
            && t.auto.iter().all(|a| t.labels.iter().any(|l| l.name == a.style));
        if !ok {
            return Err(Fault::Invalid);
        }
        let old = self.tables.clone();
        if old == t {
            return Err(Fault::Nothing);
        }
        let dim = |n: &str| {
            old.dims.iter().find(|s| s.name == n) != t.dims.iter().find(|s| s.name == n)
                || old.dims.first() != t.dims.first()
                || old.scale != t.scale
        };
        let changed: BTreeSet<String> = t
            .dims
            .iter()
            .map(|s| s.name.clone())
            .chain([String::new()])
            .chain(self.notes().values().map(|n| n.style.clone()))
            .filter(|n| dim(n))
            .collect();
        let labels: BTreeMap<String, LabelStyle> = t
            .labels
            .iter()
            .filter(|s| old.labels.iter().find(|o| o.name == s.name) != Some(s))
            .map(|s| (s.name.clone(), s.clone()))
            .collect();
        let texts: BTreeSet<String> =
            t.texts.iter().filter(|s| old.texts.iter().find(|o| o.name == s.name) != Some(s)).map(|s| s.name.clone()).collect();
        self.put_tables(t.clone());
        self.push_step(vec![], vec![], vec![]);
        self.steps[self.at - 1].tables = Some(Box::new((old, t)));
        let mut n = self.renew(|_, n| changed.contains(&n.style), |_, _| false, true);
        n += self.restyle(&labels) + self.reletter(&texts);
        Ok(n)
    }
    /// Yazı stili değişince o stildeki yazılar; bağlı etiketin boyu etiket stilinindir.
    fn reletter(&mut self, styles: &BTreeSet<String>) -> usize {
        if styles.is_empty() {
            return 0;
        }
        let uses = |s: &Self, id: u32| {
            let e = s.doc.entities.get(id as usize);
            matches!(e.kind(), Kind::Text | Kind::MText) && !e.is_deleted() && !s.on_locked_layer(id) && !s.links.contains_key(&id)
        };
        let ids: Vec<u32> = (0..self.doc.entities.len() as u32).filter(|i| uses(self, *i)).collect();
        let ids: Vec<u32> =
            ids.into_iter().filter(|i| self.entity(*i).is_ok_and(|e| e.style.is_some_and(|s| styles.contains(&s)))).collect();
        let tables = self.tables.clone();
        let made = self.edit(&ids, |e| {
            let was = e.f.clone();
            crate::job::styled(&tables, e);
            was != e.f
        });
        let n = made.map_or(0, |m| m.len());
        if n > 0 {
            self.absorb();
        }
        n
    }
    /// Stili değişen etiketler yeniden yazılır.
    fn restyle(&mut self, styles: &BTreeMap<String, LabelStyle>) -> usize {
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        let mut old = vec![];
        for (id, l) in self.links() {
            let Some(s) = l.style.as_ref().and_then(|n| styles.get(n)).filter(|_| !self.on_locked_layer(id)) else { continue };
            let (Ok(mut like), Ok(source)) = (self.entity(id), self.entity(l.source)) else { continue };
            like.f[3] = s.height;
            like.style.clone_from(&s.text_style);
            let l = Link { form: Some(s.form.clone()), digits: s.digits, ..l.clone() };
            let name = l.name.and_then(|n| self.entity(n).ok()).and_then(|e| crate::tie::name_of(&e));
            let Some(e) = derive(&like, &l, &source, name.as_deref(), s.d, &self.outside) else { continue };
            old.push(id);
            f.links.push((f.list.len(), l));
            f.list.push(e);
        }
        let n = old.len();
        let pairs: Vec<(u32, usize)> = old.iter().enumerate().map(|(k, i)| (*i, k)).collect();
        if n > 0 && self.commit_flow(old, f, &[], Bind::Renew(&pairs)).is_ok() {
            self.absorb();
        }
        n
    }
    /// Son adımı bir öncekine katar.
    pub(crate) fn absorb(&mut self) {
        let done = self.steps[self.at - 2].done.clone();
        if self.at == 2 && self.restored {
            // projeden gelen fark geri alınmaz: ayrı adım da olmaz
            self.steps.pop();
            self.at -= 1;
            return;
        }
        let from = if self.at > 2 { self.steps[self.at - 3].id } else { 0 };
        self.merge(from, done);
    }

    /// Nesnenin bu stildeki etiketleri: yazı ve bağı. `source`: nesnenin (olacak) kimliği.
    pub(crate) fn labels_of(&self, s: &LabelStyle, e: &Entity, source: u32, name: Option<(u32, String)>) -> Vec<(Entity, Link)> {
        let t = crate::ops::to_track(e);
        let shows: Vec<Shows> = match (s.target, &t) {
            (Target::Point, _) if e.kind == Kind::Point => vec![Shows::Point],
            (Target::Area, Some(t)) if t.closed && e.kind != Kind::Circle => vec![Shows::Area],
            (Target::Edges, Some(t)) if e.kind != Kind::Circle => (0..t.els.len()).map(Shows::Length).collect(),
            (Target::Line, Some(t)) if !t.closed => vec![Shows::Line],
            _ => vec![],
        };
        let mut like = text([0.0; 3], s.height, 0.0, "", [0, 0]);
        like.layer = if s.layer.trim().is_empty() { e.layer.clone() } else { Some(s.layer.trim().to_owned()) };
        like.style.clone_from(&s.text_style);
        let id = name.as_ref().map(|n| n.0);
        let of = |shows| {
            let l = Link { form: Some(s.form.clone()), style: Some(s.name.clone()), name: id, ..Link::new(source, shows, s.digits) };
            Some((derive(&like, &l, e, name.as_ref().map(|n| &n.1[..]), s.d, &self.outside)?, l))
        };
        shows.into_iter().filter_map(of).filter(|(e, _)| e.s[0].as_ref().is_some_and(|s| !s.trim().is_empty())).collect()
    }
    /// Nesneleri stille etiketler; o stille etiketli olan atlanır. `ids` boşsa görünen bütün nesneler.
    pub fn label_all(&mut self, style: &str, ids: &[u32], visible: &[bool]) -> Result<Vec<u32>, Fault> {
        let s = self.tables.labels.iter().find(|s| s.name == style).cloned().ok_or(Fault::Nothing)?;
        let ids = if ids.is_empty() { self.on_layers(visible) } else { ids.to_vec() };
        let have: BTreeSet<u32> = self.links().values().filter(|l| l.style.as_deref() == Some(style)).map(|l| l.source).collect();
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        let wants_name = s.target == Target::Area && ["{ad", "{no", "{name"].iter().any(|k| crate::fold(&s.form).contains(k));
        for id in ids {
            let kind = self.doc.entities.get(id as usize).kind();
            let fits = match s.target {
                Target::Point => kind == Kind::Point,
                _ => !matches!(
                    kind,
                    Kind::Point | Kind::Text | Kind::MText | Kind::Insert | Kind::Hatch | Kind::Dimension | Kind::Solid | Kind::Ray
                ),
            };
            if !fits || !self.alive(id) || have.contains(&id) {
                continue;
            }
            let e = self.entity(id)?;
            let name = match crate::ops::to_track(&e).filter(|_| wants_name) {
                Some(t) => self.title_in(&t),
                None => None,
            };
            for (e, l) in self.labels_of(&s, &e, id, name) {
                f.links.push((f.list.len(), l));
                f.list.push(e);
            }
            if f.list.len() > LABELS {
                return Err(Fault::TooLarge);
            }
        }
        if f.list.is_empty() {
            return Err(Fault::Nothing);
        }
        self.commit_flow(vec![], f, &[], Bind::Break)
    }
    /// Hazır etiketleri bağlarıyla tek adımda ekler.
    pub(crate) fn commit_labels(&mut self, list: Vec<(Entity, Link)>) -> Result<Vec<u32>, Fault> {
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        for (e, l) in list {
            f.links.push((f.list.len(), l));
            f.list.push(e);
        }
        self.commit_flow(vec![], f, &[], Bind::Break)
    }
    /// Alanın adını veren yazı; bağlı etiket ad olmaz.
    pub(crate) fn title_in(&mut self, t: &Track) -> Option<(u32, String)> {
        let v = crate::select::outline(t);
        let c = crate::centroid(&v);
        let points = self.point_layers();
        let ids = self.near(&box_of(&v), &[]);
        let texts = ids.into_iter().filter(|i| !self.links.contains_key(i)).filter_map(|i| {
            let e = self.doc.entities.get(i as usize);
            let p = [*e.f().first()?, *e.f().get(1)?];
            (crate::select::is_label(&e, &points) && inside(&v, p)).then(|| (dist(p, c), i))
        });
        let id = texts.min_by(|a, b| a.0.total_cmp(&b.0))?.1;
        Some((id, crate::tie::name_of(&self.entity(id).ok()?)?))
    }
    /// Adımın yeni nesneleri, kural varsa etiketlenir. İlk `mine` nesne kullanıcınındır.
    pub(crate) fn label_new(&self, f: &mut Flow, mine: usize, bind: Bind) {
        let heirs: BTreeSet<usize> = match bind {
            _ if self.tables.auto.is_empty() || self.trying => return,
            Bind::Renew(_) | Bind::Copy(..) => return,
            Bind::Follow { heirs, .. } => heirs.iter().map(|h| h.1).collect(),
            _ => BTreeSet::new(),
        };
        // eskilerin devamı değilse bile silineni olan adım (budama, bölme) yeni nesne sayılmaz
        if !f.removed.is_empty() && heirs.is_empty() || mine > LABELS {
            return;
        }
        let taken: BTreeSet<usize> = f.links.iter().map(|l| l.0).chain(f.notes.iter().map(|n| n.0)).collect();
        for k in (0..mine).filter(|k| !heirs.contains(k) && !taken.contains(k)) {
            for a in &self.tables.auto {
                let e = f.list[k].clone();
                let on = a.layer.is_empty() || crate::fold(e.layer.as_deref().unwrap_or("0")) == crate::fold(&a.layer);
                let Some(s) = self.tables.labels.iter().find(|s| s.name == a.style).filter(|_| on) else { continue };
                for (e, l) in self.labels_of(s, &e, f.first + k as u32, None) {
                    f.links.push((f.list.len(), l));
                    f.list.push(e);
                }
            }
        }
    }

    /// Bağlı etiketleri birbirinin ve noktaların üstüne gelmeyecek biçimde yerleştirir. Elle taşınan yerinde kalır. `ids` boşsa hepsi.
    pub fn declutter(&mut self, ids: &[u32]) -> Result<(Vec<u32>, Decluttered), Fault> {
        struct Item {
            id: u32,
            like: Entity,
            link: Link,
            /// aday yerler ve kutuları, en iyisi önce
            spots: Vec<(P2, Box4)>,
            at: Option<(usize, u32)>,
        }
        let chosen: BTreeSet<u32> = ids.iter().copied().collect();
        let all: Vec<(u32, Link)> = self.links().into_iter().map(|(i, l)| (i, l.clone())).collect();
        let mut out = Decluttered::default();
        let (mut fixed, mut items) = (vec![], vec![]);
        for (id, l) in all {
            let e = self.entity(id)?;
            let area = self.text_area(&e);
            if area.is_empty() {
                continue;
            }
            let wanted = (chosen.is_empty() || chosen.contains(&id)) && !self.locked(id);
            if !wanted || l.at.is_some() && !l.placed {
                out.locked += wanted as usize;
                fixed.push(box_of(&area));
                continue;
            }
            items.push((id, l, e));
        }
        if items.is_empty() {
            return Err(Fault::Nothing);
        }
        let mean = items.iter().map(|i| i.2.f[3]).sum::<f64>() / items.len() as f64;
        let mut grid = Grid::new((mean * 4.0).max(1e-6));
        fixed.into_iter().for_each(|b| {
            grid.add(b);
        });
        let mut sources: BTreeSet<u32> = BTreeSet::new();
        let mut list: Vec<Item> = vec![];
        for (id, l, like) in items {
            let source = self.entity(l.source)?;
            if l.shows == Shows::Point && sources.insert(l.source) {
                // noktanın işareti de örtülmez
                let (p, r) = ([source.f[0], source.f[1]], like.f[3] * 0.2);
                grid.add([p[0] - r, p[1] - r, p[0] + r, p[1] + r]);
            }
            let name = l.name.and_then(|n| self.entity(n).ok()).and_then(|e| crate::tie::name_of(&e));
            let d = l.style.as_ref().and_then(|n| self.tables.labels.iter().find(|s| s.name == *n)).map_or([0.6, 0.4], |s| s.d);
            let free = Link { at: None, placed: false, ..l.clone() };
            let Some(auto) = derive(&like, &free, &source, name.as_deref(), d, &self.outside) else { continue };
            let area = self.text_area(&auto);
            let (b, h) = (box_of(&area), auto.f[3]);
            let p = [auto.f[7], auto.f[8]];
            let mut spots = vec![(p, b)];
            let mut add = |q: P2| spots.push((q, [b[0] + q[0] - p[0], b[1] + q[1] - p[1], b[2] + q[0] - p[0], b[3] + q[1] - p[1]]));
            let (w, t) = (b[2] - b[0], b[3] - b[1]);
            match l.shows {
                Shows::Point | Shows::Corner(_) => {
                    // kutunun sol altı, noktanın çevresinde genişleyen halkalarda
                    let c = if l.shows == Shows::Point { [source.f[0], source.f[1]] } else { [p[0] - d[0] * h, p[1] - d[1] * h] };
                    let corner = [p[0] - b[0], p[1] - b[1]];
                    for ring in 0..12 {
                        let g = h * (0.4 + ring as f64 * 0.7);
                        let (x, y) = ([g, -w / 2.0, -w - g], [g, -t / 2.0, -t - g]);
                        for (i, j) in [(0, 0), (0, 2), (2, 0), (2, 2), (0, 1), (2, 1), (1, 0), (1, 2)] {
                            add([c[0] + x[i] + corner[0], c[1] + y[j] + corner[1]]);
                        }
                    }
                }
                Shows::Area => {
                    let Some(track) = crate::ops::to_track(&source) else { continue };
                    let ring = crate::select::outline(&track);
                    for r in 1..=8 {
                        for (x, y) in [(0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
                            let q = [p[0] + x as f64 * r as f64 * w * 0.35, p[1] + y as f64 * r as f64 * t * 0.75];
                            if inside(&ring, q) {
                                add(q);
                            }
                        }
                    }
                }
                Shows::Length(_) | Shows::Line => {
                    // kenar boyunca ve öteki yana
                    let a = auto.f[4].to_radians();
                    let (u, n) =
                        ([pegax_geom::math::cos(a), pegax_geom::math::sin(a)], [-pegax_geom::math::sin(a), pegax_geom::math::cos(a)]);
                    let side = if auto.i[1] == 3 { 1.0 } else { -1.0 };
                    for r in 0..6 {
                        for (s, k) in [(1.0, 0.0), (-1.0, 0.0), (1.0, 1.8), (-1.0, 1.8)] {
                            let (x, y) = (s * r as f64 * h * 1.5, k * side * h);
                            add([p[0] + u[0] * x + n[0] * y, p[1] + u[1] * x + n[1] * y]);
                        }
                    }
                }
            }
            list.push(Item { id, like, link: l, spots, at: None });
        }
        // komşusu çok olan önce yerleşir
        let mut busy = Grid::new(grid.cell);
        list.iter().for_each(|i| {
            busy.add(i.spots[0].1);
        });
        let mut order: Vec<(usize, usize)> = list.iter().enumerate().map(|(k, i)| (busy.hits(&i.spots[0].1, 50).len(), k)).collect();
        order.sort_by_key(|o| (std::cmp::Reverse(o.0), o.1));
        let mut owner: HashMap<u32, usize> = HashMap::new();
        let mut left = vec![];
        for (_, k) in order {
            match list[k].spots.iter().position(|s| grid.hits(&s.1, 1).is_empty()) {
                Some(s) => {
                    let g = grid.add(list[k].spots[s].1);
                    owner.insert(g, k);
                    list[k].at = Some((s, g));
                }
                None => left.push(k),
            }
        }
        // sığmayan için: tek etiketi başka yere kayabilecek bir aday
        'left: for k in left {
            for s in 0..list[k].spots.len() {
                let spot = list[k].spots[s].1;
                let hits = grid.hits(&spot, 2);
                let [g] = hits[..] else { continue };
                let Some(&o) = owner.get(&g) else { continue };
                grid.remove(g);
                let mine = grid.add(spot);
                if let Some(q) = list[o].spots.iter().position(|x| grid.hits(&x.1, 1).is_empty()) {
                    owner.remove(&g);
                    owner.insert(mine, k);
                    list[k].at = Some((s, mine));
                    let moved = grid.add(list[o].spots[q].1);
                    owner.insert(moved, o);
                    list[o].at = Some((q, moved));
                    continue 'left;
                }
                grid.remove(mine);
                let again = grid.add(list[o].spots[list[o].at.map_or(0, |a| a.0)].1);
                owner.remove(&g);
                owner.insert(again, o);
                list[o].at = list[o].at.map(|a| (a.0, again));
            }
            out.overlaps += 1;
        }
        let mut f = Flow::new(self.doc.entities.len() as u32, vec![], vec![]);
        let mut old = vec![];
        for i in &list {
            let s = i.at.map_or(0, |a| a.0);
            out.count += 1;
            let l = Link { at: (s > 0).then_some(i.spots[s].0), placed: s > 0, ..i.link.clone() };
            let (Ok(source), name) = (self.entity(l.source), l.name.and_then(|n| self.entity(n).ok())) else { continue };
            let name = name.and_then(|e| crate::tie::name_of(&e));
            let d = l.style.as_ref().and_then(|n| self.tables.labels.iter().find(|s| s.name == *n)).map_or([0.6, 0.4], |s| s.d);
            // yeri değişen yazının hizası türetilen halininkidir
            let free = Link { at: None, placed: false, ..l.clone() };
            let Some(mut like) = derive(&i.like, &free, &source, name.as_deref(), d, &self.outside) else { continue };
            like.f[2] = i.like.f[2];
            let Some(e) = derive(&like, &l, &source, name.as_deref(), d, &self.outside) else { continue };
            if e == i.like && l == i.link {
                continue;
            }
            old.push(i.id);
            f.links.push((f.list.len(), l));
            f.list.push(e);
        }
        if old.is_empty() {
            return Ok((vec![], out));
        }
        let pairs: Vec<(u32, usize)> = old.iter().enumerate().map(|(k, i)| (*i, k)).collect();
        Ok((self.commit_flow(old, f, &[], Bind::Renew(&pairs))?, out))
    }
}
