//! Kavşak modülünün çizimle bağı: yollar, çizimin bir katmanındaki eksen çizgileridir; en az üç kolun buluştuğu yer kavşaktır.
//! Elle verilen değerler yerle, kollar yönle saklanır.

use crate::cadastre::Land;
use crate::task::TaskError;
use crate::Work;
use pegax_cadastre::polygon::Arcs;
use pegax_cadastre::P2;
use pegax_calc::junction::{self, Arm, Path, Plan, Problem, Round};
use pegax_edit::prims::{self, dist, El, Prim};
use pegax_geom::math::atan2;
use pegax_model::Entity;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::f64::consts::TAU;

/// Bu yakınlıkta buluşan eksenler aynı kavşaktadır, m.
const TOL: f64 = 0.05;
/// Düz sayılan eksenin doğrudan en büyük sapması, m.
const STRAIGHT: f64 = 0.1;
/// Yönleri bu kadar yakın iki kol birdir (iki kez çizilmiş eksen), radyan.
const SAME_DIR: f64 = 0.02;
/// Elle verilen değer, yönü bu kadar yakın kolundur, derece.
const NEAR_DIR: f64 = 5.0;
/// Kolun düz uzunluğu en çok buraya kadar aranır, m.
const FAR: f64 = 500.0;
const MAX_LINES: usize = 50_000;
const MAX: usize = 500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Plain,
    Round,
    /// kavşak düzenlenmez
    None,
}

/// Elle verilen kol değeri; boş alan genel ayardandır.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ArmEdit {
    /// kavşaktan çıkış yönü, doğudan saat yönünün tersine derece
    pub dir: f64,
    /// dışarı bakana göre eksenden sol ve sağ kenara
    pub left: Option<f64>,
    pub right: Option<f64>,
    /// solundaki köşenin yarıçapı
    pub radius: Option<f64>,
    /// yol verir; boşsa ana yol en düz giden iki koldur
    pub yields: Option<bool>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Edit {
    pub at: P2,
    pub kind: Kind,
    pub arms: Vec<ArmEdit>,
    /// dış dairenin yarıçapı
    pub outer: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub layer: String,
    /// eksenden kenara, m
    pub half: f64,
    /// köşe yarıçapı
    pub radius: f64,
    /// bordürün kollarda sürdüğü uzunluk
    pub reach: f64,
    /// dönel kavşak: dış yarıçap, dönüş yolu, kamyon halkası, giriş ve çıkış yarıçapı, ayırıcı adanın eni ve boyu
    pub outer: f64,
    pub ring: f64,
    pub apron: f64,
    pub entry: f64,
    pub exit: f64,
    pub splitter: [f64; 2],
    pub left_hand: bool,
    /// ana yolun hızı (km/sa) ve gereken boşluk (sn)
    pub speed: f64,
    pub gap: f64,
    pub junctions: Vec<Edit>,
}
impl Default for Settings {
    fn default() -> Settings {
        Settings {
            layer: String::new(),
            half: 3.5,
            radius: 10.0,
            reach: 30.0,
            outer: 18.0,
            ring: 7.0,
            apron: 0.0,
            entry: 20.0,
            exit: 25.0,
            splitter: [3.0, 12.0],
            left_hand: false,
            speed: 50.0,
            gap: 7.5,
            junctions: vec![],
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Job {
    /// `draw`: çizileceği katmanların ön adı
    Solve { settings: Settings, draw: Option<String> },
}

/// Eksen parçaları; aynı çizginin art arda parçaları `next` ile bağlıdır.
struct Lines {
    els: Vec<El>,
    /// parçanın başında ve sonunda süren parça
    next: Vec<[Option<usize>; 2]>,
}

fn lines(land: &Land, layer: &str) -> Result<Lines, TaskError> {
    if layer.trim().is_empty() {
        return Err(TaskError::new("cad_layer", ""));
    }
    let mut out = Lines { els: vec![], next: vec![] };
    for id in land.ids(layer) {
        let first = out.els.len();
        for p in prims::of(land.editor.doc(), id as usize) {
            let Prim::Curve { el, .. } = p else { continue };
            let ends = [el.at(0.0), el.at(1.0)];
            if el.length() > 1e-6 && el.length().is_finite() && ends.iter().flatten().all(|v| v.is_finite()) {
                let k = out.els.len();
                out.next.push([None, None]);
                if k > first && dist(out.els[k - 1].at(1.0), ends[0]) <= TOL {
                    out.next[k][0] = Some(k - 1);
                    out.next[k - 1][1] = Some(k);
                }
                out.els.push(el);
            }
        }
        let last = out.els.len();
        // kapalı çizgi
        if last > first + 2 && dist(out.els[last - 1].at(1.0), out.els[first].at(0.0)) <= TOL {
            out.next[first][0] = Some(last - 1);
            out.next[last - 1][1] = Some(first);
        }
        if last > MAX_LINES {
            return Err(TaskError::new("jun_lines", MAX_LINES));
        }
    }
    if out.els.is_empty() {
        return Err(TaskError::new("cad_empty", layer.trim()));
    }
    Ok(out)
}

/// Kavşak adayı: yeri ve üstünden geçen eksen parçaları (parça, parametre).
struct Node {
    at: P2,
    on: Vec<(usize, f64)>,
}

fn nodes(l: &Lines) -> Vec<Node> {
    let boxes: Vec<_> = l
        .els
        .iter()
        .map(|e| {
            let mut b = prims::EMPTY;
            e.grow(&mut b);
            [b[0] - TOL, b[1] - TOL, b[2] + TOL, b[3] + TOL]
        })
        .collect();
    let mut order: Vec<usize> = (0..l.els.len()).collect();
    order.sort_by(|a, b| boxes[*a][0].total_cmp(&boxes[*b][0]));
    let mut out: Vec<Node> = vec![];
    let mut cells: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    let cell = |p: P2| p.map(|v| (v / (4.0 * TOL)).floor() as i64);
    let mut add = |p: P2, on: [(usize, f64); 2]| {
        let [x, y] = cell(p);
        let mut around = (-1..=1).flat_map(|i| (-1..=1).map(move |j| [x + i, y + j]));
        let found = around.find_map(|c| cells.get(&c)?.iter().copied().find(|i| dist(out[*i].at, p) <= TOL));
        let i = found.unwrap_or_else(|| {
            out.push(Node { at: p, on: vec![] });
            cells.entry([x, y]).or_default().push(out.len() - 1);
            out.len() - 1
        });
        for (k, t) in on {
            if !out[i].on.iter().any(|o| o.0 == k && (o.1 - t).abs() * l.els[k].length() <= 2.0 * TOL) {
                out[i].on.push((k, t));
            }
        }
    };
    let mut active: Vec<usize> = vec![];
    for &i in &order {
        let (b, e) = (boxes[i], &l.els[i]);
        active.retain(|j| boxes[*j][2] >= b[0]);
        for &j in &active {
            let c = boxes[j];
            if c[3] < b[1] || c[1] > b[3] {
                continue;
            }
            let o = &l.els[j];
            // uçların değmesi, kesişme hesabının yuvarlamasına bırakılmaz
            for t in [0.0, 1.0] {
                for (x, y, i, j) in [(e, o, i, j), (o, e, j, i)] {
                    let p = x.at(t);
                    let u = y.nearest(p);
                    if dist(y.at(u), p) <= TOL {
                        add(p, [(i, t), (j, u)]);
                    }
                }
            }
            for (t, u) in e.meets(o) {
                if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                    add(e.at(t), [(i, t), (j, u)]);
                }
            }
        }
        active.push(i);
    }
    out
}

/// Kolun yönü ve eksenin `STRAIGHT`'ten az saparak sürdüğü uzunluk; başka kavşağa varıyorsa yarı yol.
fn arm(l: &Lines, at: P2, (mut k, mut t): (usize, f64), forward: bool, stops: &[P2]) -> Option<(f64, f64)> {
    let mut end = forward as usize;
    let e = &l.els[k];
    let edge = |end: usize| if end == 1 { 1.0 } else { 0.0 };
    let left = (edge(end) - t).abs() * e.length();
    if left <= TOL {
        return None;
    }
    let step = (0.01 / e.length()).min((edge(end) - t).abs());
    let q = e.at(if end == 1 { t + step } else { t - step });
    let d = dist(q, at);
    let u = if matches!(e, El::Seg(..)) {
        let far = e.at(edge(end));
        let d = dist(far, at);
        [(far[0] - at[0]) / d, (far[1] - at[1]) / d]
    } else {
        [(q[0] - at[0]) / d, (q[1] - at[1]) / d]
    };
    let local = |p: P2| {
        let v = [p[0] - at[0], p[1] - at[1]];
        [v[0] * u[0] + v[1] * u[1], u[0] * v[1] - u[1] * v[0]]
    };
    let mut reach = 0.0f64;
    let mut seen = 0;
    'walk: loop {
        let e = &l.els[k];
        let n = if matches!(e, El::Seg(..)) { 1 } else { ((e.length() / 0.5).ceil() as usize).clamp(1, 10_000) };
        for i in 1..=n {
            let p = local(e.at(t + (edge(end) - t) * i as f64 / n as f64));
            if p[1].abs() > STRAIGHT || p[0] <= reach {
                break 'walk;
            }
            reach = p[0];
            if reach > FAR {
                break 'walk;
            }
        }
        seen += 1;
        let Some(m) = l.next[k][end].filter(|_| seen <= l.els.len()) else { break };
        // komşu parçanın hangi ucundan girildi
        end = if l.next[m][0] == Some(k) && end == 1 { 1 } else { 0 };
        (k, t) = (m, if end == 1 { 0.0 } else { 1.0 });
    }
    let others = stops.iter().map(|p| local(*p)).filter(|p| p[0] > 2.0 * TOL && p[0] <= reach + TOL && p[1].abs() <= STRAIGHT);
    let near = others.map(|p| p[0] / 2.0).fold(reach, f64::min);
    Some((atan2(u[1], u[0]).rem_euclid(TAU), near))
}

struct Junction {
    at: P2,
    edit: Edit,
    arms: Vec<Arm>,
    radii: Vec<f64>,
    yields: Vec<bool>,
    plan: Option<Result<Plan, Problem>>,
}

fn apart(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(TAU);
    d.min(TAU - d)
}

fn junctions(land: &Land, s: &Settings) -> Result<Vec<Junction>, TaskError> {
    let good = |v: Option<f64>, low: f64| v.is_none_or(|v| v.is_finite() && v >= low);
    let edits = s.junctions.iter().all(|e| {
        let arms = e.arms.iter().all(|a| a.dir.is_finite() && good(a.left, 0.1) && good(a.right, 0.1) && good(a.radius, 0.0));
        arms && good(e.outer, 0.1)
    });
    let sizes = good(Some(s.half), 0.1) && [s.radius, s.reach, s.speed, s.gap].iter().all(|v| v.is_finite() && *v >= 0.0);
    if !edits || !sizes {
        return Err(TaskError::new("invalid", ""));
    }
    let l = lines(land, &s.layer)?;
    let found = nodes(&l);
    // önce kolların sayısı: yakındaki kavşak, kolun boyunu sınırlar
    let arms_of = |n: &Node, stops: &[P2]| {
        let ways = n.on.iter().flat_map(|o| [(*o, false), (*o, true)]);
        let mut v: Vec<(f64, f64)> = ways.filter_map(|(o, f)| arm(&l, n.at, o, f, stops)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.dedup_by(|b, a| {
            let same = apart(a.0, b.0) < SAME_DIR;
            if same {
                a.1 = a.1.max(b.1);
            }
            same
        });
        if v.len() > 1 && apart(v[0].0, v[v.len() - 1].0) < SAME_DIR {
            v.pop();
        }
        v
    };
    let real: Vec<&Node> = found.iter().filter(|n| arms_of(n, &[]).len() > 2).collect();
    if real.is_empty() {
        return Err(TaskError::new("jun_none", s.layer.trim()));
    }
    if real.len() > MAX {
        return Err(TaskError::new("jun_many", MAX));
    }
    let stops: Vec<P2> = real.iter().map(|n| n.at).collect();
    let mut out = vec![];
    for n in real {
        let edit = s.junctions.iter().find(|e| dist(e.at, n.at) <= TOL).cloned().unwrap_or(Edit { at: n.at, ..Default::default() });
        let own = |dir: f64| {
            let away = |e: &&ArmEdit| apart(e.dir.to_radians(), dir);
            edit.arms.iter().min_by(|a, b| away(a).total_cmp(&away(b))).filter(|e| away(e) < NEAR_DIR.to_radians())
        };
        let ways = arms_of(n, &stops);
        let arms: Vec<Arm> = ways
            .iter()
            .map(|&(dir, length)| {
                let e = own(dir);
                let side = |f: fn(&ArmEdit) -> Option<f64>| e.and_then(f).unwrap_or(s.half);
                Arm { dir, left: side(|e| e.left), right: side(|e| e.right), length }
            })
            .collect();
        let radii: Vec<f64> = arms.iter().map(|a| own(a.dir).and_then(|e| e.radius).unwrap_or(s.radius)).collect();
        // ana yol: birbirinin en düz devamı olan iki kol; eşitse geniş olan
        let pairs = (0..arms.len()).flat_map(|i| (0..i).map(move |j| [j, i]));
        let bend = |[i, j]: &[usize; 2]| {
            let width = [*i, *j].iter().map(|k| arms[*k].left + arms[*k].right).sum::<f64>();
            ((apart(arms[*i].dir, arms[*j].dir) * -100.0).round() + 0.0, -width)
        };
        let main = pairs
            .min_by(|a, b| {
                let (p, q) = (bend(a), bend(b));
                p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1))
            })
            .unwrap_or([0, 1]);
        let yields = (0..arms.len()).map(|i| own(arms[i].dir).and_then(|e| e.yields).unwrap_or(!main.contains(&i))).collect();
        let round = Round {
            outer: edit.outer.unwrap_or(s.outer),
            ring: s.ring,
            apron: s.apron,
            entry: s.entry,
            exit: s.exit,
            splitter: s.splitter,
            left_hand: s.left_hand,
        };
        let plan = match edit.kind {
            Kind::Plain => Some(junction::plain(n.at, &arms, &radii, s.reach)),
            Kind::Round => Some(junction::roundabout(n.at, &arms, &round, s.reach)),
            Kind::None => None,
        };
        out.push(Junction { at: n.at, edit, arms, radii, yields, plan });
    }
    // yukarıdan aşağıya, soldan sağa
    out.sort_by(|a, b| b.at[1].total_cmp(&a.at[1]).then(a.at[0].total_cmp(&b.at[0])));
    Ok(out)
}

impl Junction {
    /// Yol veren her kol için ana yolun iki yönü.
    fn sight(&self, s: &Settings) -> Vec<[P2; 3]> {
        if self.edit.kind != Kind::Plain {
            return vec![];
        }
        let d = junction::sight_distance(s.speed, s.gap);
        let n = self.arms.len();
        let pairs = (0..n).filter(|i| self.yields[*i]).flat_map(|i| (0..n).filter(|j| !self.yields[*j]).map(move |j| (i, j)));
        pairs.filter_map(|(i, j)| junction::sight_triangle(self.at, &self.arms, i, j, d, s.left_hand)).collect()
    }
    fn json(&self, i: usize, s: &Settings, layers: &[pegax_calc::road::Layer]) -> Value {
        let arms: Vec<Value> = (0..self.arms.len())
            .map(|k| {
                let a = &self.arms[k];
                json!({ "dir": a.dir.to_degrees(), "left": a.left, "right": a.right, "radius": self.radii[k], "yields": self.yields[k], "length": a.length })
            })
            .collect();
        let mut v = json!({ "name": format!("K{}", i + 1), "at": self.at, "kind": self.edit.kind, "arms": arms, "sight": self.sight(s) });
        match &self.plan {
            Some(Ok(p)) => {
                v["area"] = p.area.into();
                v["islandArea"] = p.island_area.into();
                v["kerbs"] = p.kerbs.iter().map(|k| flat(k, false)).collect::<Vec<_>>().into();
                v["islands"] = p.islands.iter().map(|k| flat(k, true)).collect::<Vec<_>>().into();
                let amount = |l: &pegax_calc::road::Layer| {
                    let volume = p.area * l.depth();
                    json!({ "name": l.name, "volume": volume, "mass": l.density.map(|d| d * volume) })
                };
                v["layers"] = layers.iter().map(amount).collect::<Vec<_>>().into();
                if self.edit.kind == Kind::Round {
                    let outer = self.edit.outer.unwrap_or(s.outer);
                    let g = Round { outer, ring: s.ring, apron: 0.0, entry: 1.0, exit: 1.0, splitter: [0.0; 2], left_hand: false };
                    v["speed"] = junction::circulating_speed(&g).into();
                }
            }
            Some(Err(e)) => v["problem"] = json!(e),
            None => {}
        }
        v
    }
}

/// Önizleme için kırık çizgi (yay başına 5°'den sık).
fn flat(p: &Path, closed: bool) -> Value {
    let mut out: Vec<P2> = vec![];
    let n = p.len();
    for (i, a) in p.iter().enumerate() {
        out.push([a[0], a[1]]);
        if a[2] != 0.0 && (closed || i + 1 < n) {
            let b = p[(i + 1) % n];
            let arc = El::Arc(prims::Arc::bulge([a[0], a[1]], [b[0], b[1]], a[2]));
            let k = ((4.0 * atan2(a[2].abs(), 1.0)) / 0.087).ceil().max(2.0) as usize;
            out.extend((1..k).map(|i| arc.at(i as f64 / k as f64)));
        }
    }
    if closed {
        out.push(out[0]);
    }
    json!(out)
}

fn draw(j: &Junction, i: usize, s: &Settings, name: &str, out: &mut Vec<Entity>) {
    let mut put = |kind: &str, e: Option<Entity>| {
        out.extend(e.map(|mut e| {
            e.layer = Some(format!("{name}_{kind}"));
            e
        }))
    };
    let vertices = |p: &Path| p.iter().map(|v| [v[0], v[1], 0.0, v[2]]).collect::<Vec<_>>();
    if let Some(Ok(p)) = &j.plan {
        p.kerbs.iter().for_each(|k| put("BORDUR", pegax_edit::path(&vertices(k), false)));
        p.islands.iter().for_each(|k| put("ADA", pegax_edit::path(&vertices(k), true)));
        if j.edit.kind == Kind::Round && s.apron > 0.0 {
            let r = j.edit.outer.unwrap_or(s.outer) - s.ring;
            let ring = [[j.at[0] + r, j.at[1], 0.0, 1.0], [j.at[0] - r, j.at[1], 0.0, 1.0]];
            put("ADA", pegax_edit::path(&ring, true));
        }
        for t in j.sight(s) {
            put("GORUS", pegax_edit::path(&t.map(|p| [p[0], p[1], 0.0, 0.0]), true));
        }
        put("YAZI", Some(pegax_edit::text([j.at[0], j.at[1], 0.0], 1.5, 0.0, &format!("K{}", i + 1), [1, 2])));
    }
}

impl Work {
    pub(crate) fn junction(&self, job: Job) -> Result<Value, TaskError> {
        let Job::Solve { settings, draw: layer } = job;
        let works = self.current_terrain().works();
        let layers = works.as_ref().map_or(&[][..], |w| w.design().layers());
        let mut e = self.editor();
        let found = junctions(&Land { editor: &e, arcs: Arcs::default() }, &settings)?;
        let list: Vec<Value> = found.iter().enumerate().map(|(i, j)| j.json(i, &settings, layers)).collect();
        if let Some(name) = layer {
            let mut added = vec![];
            found.iter().enumerate().for_each(|(i, j)| draw(j, i, &settings, name.trim(), &mut added));
            if added.is_empty() {
                return Err(TaskError::new("jun_empty", ""));
            }
            e.commit(vec![], &added)?;
        }
        Ok(json!({ "junctions": list, "sight": junction::sight_distance(settings.speed, settings.gap) }))
    }
}
