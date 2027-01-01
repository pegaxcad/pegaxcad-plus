//! Projedeki yollar: her birinin tasarımı ve kübajı ayrı düğümdür; bağlı yol ana yolunun tasarımına bağımlıdır.

use crate::road::Works;
use crate::{lock, Ground, Settings, Terrain, Value, Work};
use pegax_calc::alignment::Problem;
use pegax_calc::check::Severity;
use pegax_calc::earthwork::End;
use pegax_calc::profile::Pvi;
use pegax_calc::road::{Design, Link, Road};
use pegax_graph::{Graph, NodeId};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Projedeki bir yol.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NamedRoad {
    pub id: u32,
    pub name: String,
    pub road: Road,
}

/// Yol listesinin satırı; seçenek karşılaştırması bu sayılardandır.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadLine {
    pub id: u32,
    pub name: String,
    pub length: f64,
    pub cut: f64,
    pub fill: f64,
    pub balance: f64,
    /// KGM denetiminin hata ve uyarı sayısı
    pub errors: usize,
    pub warnings: usize,
    pub problems: Vec<Problem>,
    /// bağlandığı yol kendisine bağlı: bağ uygulanmadı
    pub cycle: bool,
    /// en dik eğim (%) ve en küçük yarıçap
    pub grade: f64,
    pub radius: Option<f64>,
}

/// Çalışılmayan yolun düğümleri.
pub(crate) struct Own {
    road: NodeId,
    pub design: NodeId,
    pub works: NodeId,
    cycle: bool,
}

macro_rules! get {
    ($value:expr, $kind:ident) => {
        match $value {
            Value::$kind(v) => v,
            _ => unreachable!("graf düğümü: {}", stringify!($kind)),
        }
    };
}

/// Bağımlılıklar: zemin, yol, tabaka yüzeyleri (`strata` sırasıyla), bağlanılan yolların tasarımı (`links` sırasıyla).
pub(crate) fn design(v: &[&Value]) -> Value {
    let (Some(g), Some(r)) = (get!(v[0], Ground), get!(v[1], Road)) else { return Value::Design(None) };
    let on: Vec<usize> = r.strata.iter().enumerate().filter(|s| s.1.surface.is_some()).map(|s| s.0).collect();
    let mains = v.get(2 + on.len()..).unwrap_or(&[]);
    let ground = |a: &pegax_calc::alignment::Alignment| crate::road::ground(a, &g.tin);
    let linked;
    let mut road: &Road = r;
    if !r.links.is_empty() {
        let mains: Vec<Option<&Design>> = mains.iter().map(|m| get!(m, Design).as_deref().and_then(|d| d.as_ref().ok())).collect();
        if let Ok(own) = Design::new(r, ground) {
            linked = follow(r, &own, &mains);
            road = &linked;
        }
    }
    let mut d = Design::new(road, ground);
    if let Ok(d) = &mut d {
        for (i, top) in on.iter().zip(&v[2..]) {
            if let Some(t) = get!(top, Ground) as &Option<Arc<Ground>> {
                d.set_stratum(*i, t.tin.clone());
            }
        }
    }
    Value::Design(Some(Arc::new(d)))
}
pub(crate) fn works(v: &[&Value]) -> Value {
    let (Some(g), Some(Ok(d))) = (get!(v[0], Ground), get!(v[1], Design).as_deref()) else { return Value::Works(None) };
    Value::Works(Some(Arc::new(Works::new(d, &g.tin))))
}

/// Ana yolun kaplamasının `p`'deki kotu ve `u` yönündeki eğimi; kaplamanın dışında kenarın eğimi sürer.
pub fn paving(main: &Design, p: [f64; 2], u: [f64; 2]) -> [f64; 2] {
    let level = |p: [f64; 2]| {
        let (s, off) = main.alignment.project(p);
        let side = main.sides(s)[(off > 0.0) as usize];
        main.profile.z(s) + side.slope * (off.abs() - side.median).max(0.0)
    };
    const D: f64 = 0.5;
    let z = level(p);
    [z, (level([p[0] + u[0] * D, p[1] + u[1] * D]) - z) / D]
}

/// Uç kotlarını (ve eğimlerini) bağlandığı yollardan alan yol. Uç, ana yolun ekseninden ne kadar uzaktaysa kot o yerdeki kaplamanındır.
fn follow(r: &Road, own: &Design, mains: &[Option<&Design>]) -> Road {
    let l = own.alignment.length;
    let mut pvis: Vec<Pvi> = if r.pvis.len() < 2 {
        own.profile.pvis.iter().map(|p| Pvi { s: p.s + own.start, l: None, ..*p }).collect()
    } else {
        r.pvis.clone()
    };
    pvis.sort_by(|a, b| a.s.total_cmp(&b.s));
    for (Link { end, grade, .. }, main) in r.links.iter().zip(mains) {
        let Some(main) = main else { continue };
        let at = own.alignment.at(if *end { l } else { 0.0 });
        // yolun içine doğru
        let u = if *end { [-at.u[0], -at.u[1]] } else { at.u };
        let [z, slope] = paving(main, at.p, u);
        let edge = own.start + if *end { l } else { 0.0 };
        let i = if *end { pvis.len() - 1 } else { 0 };
        pvis[i] = Pvi { s: edge, z, l: None, ..pvis[i] };
        let by = grade.clamp(0.0, l / 3.0);
        if by > 0.1 {
            let s = if *end { edge - by } else { edge + by };
            let inside = |p: &Pvi| if *end { p.s < edge && p.s > s - 1.0 } else { p.s > edge && p.s < s + 1.0 };
            pvis.retain(|p| !inside(p));
            pvis.push(Pvi { s, z: z + slope * by, ..Default::default() });
            pvis.sort_by(|a, b| a.s.total_cmp(&b.s));
        }
    }
    Road { pvis, ..r.clone() }
}

fn plain(r: &Road) -> Option<Box<Road>> {
    (!r.pis.is_empty()).then(|| Box::new(Road { station: None, ..r.clone() }))
}

impl Settings {
    /// Kullanılmayan en küçük yol kimliği.
    pub fn next_road(&self) -> u32 {
        self.roads.iter().map(|r| r.id).chain([self.road_id]).max().unwrap_or(0) + 1
    }
}

impl Work {
    /// Yolların düğümlerini ve bağlarını ayarlara uydurur.
    pub(crate) fn settle_roads(&mut self, s: &Settings) {
        const INPUT: &str = "girdi düğümü";
        let n = &self.n;
        let g: &mut Graph<Value> = &mut self.graph;
        for r in &s.roads {
            if self.roads.contains_key(&r.id) {
                continue;
            }
            let road = g.input(Value::Road(None));
            let design = g.computed(&[n.ground, road], design);
            let works = g.computed(&[n.ground, design], works);
            for (id, name) in [(design, "öteki yol"), (works, "öteki yolun kübajı")] {
                g.name(id, name);
                self.made.push((name, id));
            }
            self.roads.insert(r.id, Own { road, design, works, cycle: false });
        }
        let main = |id: u32| if s.road.is_some() && id == s.road_id { Some(n.design) } else { None };
        let mains = |id: u32| {
            main(id).or_else(|| Some(self.roads.get(&id).filter(|_| s.roads.iter().any(|r| r.id == id))?.design)).unwrap_or(n.no_design)
        };
        let deps = |road: NodeId, r: Option<&Road>| {
            let mut v = vec![n.ground, road];
            if let Some(r) = r {
                let tops = r.strata.iter().filter_map(|t| t.surface);
                v.extend(tops.map(|id| self.own.get(&id).filter(|_| s.surface(id).is_some()).map_or(n.no_ground, |o| o.ground)));
                v.extend(r.links.iter().map(|l| mains(l.road)));
            }
            v
        };
        let mut wanted = vec![(None, n.design, n.road, deps(n.road, s.road.as_ref()))];
        for (id, o) in &self.roads {
            wanted.push((Some(*id), o.design, o.road, deps(o.road, s.roads.iter().find(|r| r.id == *id).map(|r| &r.road))));
        }
        // önce değişen bağlar boşaltılır: ara durumda sahte döngü olmasın
        let mut cycles = vec![];
        if wanted.iter().any(|w| g.deps(w.1) != w.3) {
            for (_, node, road, _) in wanted.iter().filter(|w| g.deps(w.1) != w.3).collect::<Vec<_>>() {
                g.rewire(*node, &[n.ground, *road]).expect("bağsız düğüm");
            }
            for (id, node, _, d) in &wanted {
                if g.deps(*node) != *d && g.rewire(*node, d).is_err() {
                    // kapanan zincirdeki bağ uygulanmaz
                    let own: Vec<NodeId> = self.own.values().map(|o| o.ground).chain([n.ground, n.no_ground]).collect();
                    let cut: Vec<NodeId> =
                        d.iter().enumerate().map(|(i, k)| if i < 2 || own.contains(k) { *k } else { n.no_design }).collect();
                    g.rewire(*node, &cut).expect("bağsız düğüm");
                    cycles.push(*id);
                }
            }
            self.road_cycle = cycles.contains(&None);
            for (id, o) in &mut self.roads {
                o.cycle = cycles.contains(&Some(*id));
            }
        }
        for (id, o) in &self.roads {
            let r = s.roads.iter().find(|r| r.id == *id).and_then(|r| plain(&r.road));
            g.set(o.road, Value::Road(r)).expect(INPUT);
        }
    }
    pub(crate) fn road_lines(&self, s: &Settings) -> Vec<RoadLine> {
        let g = &self.graph;
        let line = |id: u32, name: &str, design: NodeId, works: NodeId, cycle: bool| {
            let d = get!(g.get(design), Design).as_deref()?;
            let w = get!(g.get(works), Works).as_deref();
            let ok = d.as_ref().ok();
            let count = |k: Severity| w.map_or(0, |w| w.issues.iter().filter(|i| i.severity == k).count());
            let grades = |d: &Design| (0..d.profile.pvis.len() - 1).map(|i| d.profile.grade(i).abs() * 100.0).fold(0.0, f64::max);
            Some(RoadLine {
                id,
                name: name.to_owned(),
                length: ok.map_or(0.0, |d| d.alignment.length),
                cut: w.map_or(0.0, |w| w.table.cut),
                fill: w.map_or(0.0, |w| w.table.fill),
                balance: w.and_then(|w| w.table.rows.last()).map_or(0.0, |r| r.mass),
                errors: count(Severity::Error),
                warnings: count(Severity::Warning),
                problems: d.as_ref().err().cloned().unwrap_or_default(),
                cycle,
                grade: ok.map_or(0.0, grades),
                radius: ok.and_then(|d| d.alignment.curves.iter().map(|c| c.r.min(c.r2)).min_by(f64::total_cmp)),
            })
        };
        let mut out: Vec<RoadLine> =
            s.roads.iter().filter_map(|r| self.roads.get(&r.id).and_then(|o| line(r.id, &r.name, o.design, o.works, o.cycle))).collect();
        if s.road.as_ref().is_some_and(|r| !r.pis.is_empty()) {
            out.extend(line(s.road_id, &s.road_name, self.n.design, self.n.works, self.road_cycle));
        }
        out.sort_by_key(|l| l.id);
        out
    }
}

/// Çalışılmayan yolun plandaki çizgileri.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RoadPlan {
    pub id: u32,
    /// eksen, sol ve sağ kenar
    pub lines: Vec<Vec<[f64; 2]>>,
    /// sol ve sağ şev ucu; zeminle buluşmadığı yerde `null`
    pub toes: Vec<Vec<Option<[f64; 2]>>>,
}

impl Terrain {
    /// Çalışılan dışındaki yollar.
    pub fn other_roads(&self) -> Vec<RoadPlan> {
        let w = lock(&self.work);
        let plan = |l: &Vec<[f64; 3]>| l.iter().map(|p| [p[0], p[1]]).collect();
        let toe = |l: &Vec<[f64; 3]>| l.iter().map(|p| Some([p[0], p[1]]).filter(|p| !(p[0] + p[1]).is_nan())).collect();
        let each = |(id, o): (&u32, &Own)| {
            let w = get!(w.graph.get(o.works), Works).as_deref()?;
            Some(RoadPlan { id: *id, lines: w.lines.iter().map(plan).collect(), toes: w.toes.iter().map(toe).collect() })
        };
        w.roads.iter().filter_map(each).collect()
    }
    /// Yolun kuralı, duvarı ve tabaka hacimleri: istasyon, sol ve sağda uygulanan ilk kuralın sırası, duvar yükseklikleri, uçların türü.
    pub fn slope_strip(&self, id: Option<u32>) -> Option<SlopeStrip> {
        let r = self.works_of(id)?;
        let t = &r.works.table;
        let row = |(row, rules): (&pegax_calc::earthwork::Row, &[Vec<usize>; 2])| StripRow {
            s: row.s + r.works.start,
            rules: rules.clone(),
            walls: row.walls,
            cut: row.ends.map(|e| e == End::Cut),
        };
        Some(SlopeStrip {
            rows: t.rows.iter().zip(&t.rules).map(row).collect(),
            classes: t.classes.clone(),
            rules: r.design().rules().to_vec(),
        })
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StripRow {
    pub s: f64,
    pub rules: [Vec<usize>; 2],
    pub walls: [f64; 2],
    pub cut: [bool; 2],
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SlopeStrip {
    pub rows: Vec<StripRow>,
    /// tabakalara göre kazı, m³
    pub classes: Vec<f64>,
    pub rules: Vec<pegax_calc::slope::SlopeRule>,
}
