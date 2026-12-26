//! Altyapı modülünün çizimle bağı: şebeke, çizimin bir katmanındaki çizgilerdir. Çizgilerin uçları, köşeleri ve birleşme yerleri
//! baca (içme suyunda düğüm) olur; zemin kotu açık araziden okunur. Elle verilen değerler yerle saklanır.

use crate::cadastre::{number, words, Land};
use crate::task::TaskError;
use crate::Work;
use pegax_cadastre::polygon::Arcs;
use pegax_cadastre::{Shape, P2};
use pegax_edit::prims::{self, dist, El, Prim};
use pegax_geom::math::{atan2, to_degrees};
use pegax_landxml::{Network, Size, Structure};
use pegax_model::Entity;
use pegax_pipe::flow::{Rain, Sewage};
use pegax_pipe::gravity::{self, Flags, Manhole, Reach, Rules, Trench, Works};
use pegax_pipe::pressure::{self, Law, Link};
use pegax_terrain::scene::{Mesh, Part};
use pegax_terrain::Terrain;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Bu yakınlıktaki uçlar aynı bacadır, m.
const TOL: f64 = 0.02;
/// Elle verilen değer, yeri bu kadar yakındaki baca ya da boruya aittir, m.
const SAME: f64 = 0.05;
/// Baca adı, bu yakınlıktaki yazıdan alınır, m.
const NAME: f64 = 10.0;
/// Zemin, boru boyunca bu aralıkla okunur, m.
const STEP: f64 = 5.0;
/// Bundan küçük debi (m³/s) yuvarlama artığıdır: boru çizildiği, pompa bastığı yönde yazılır.
const STILL: f64 = 1e-9;
/// En çok baca: hesap her değişiklikte yenilenir.
const MAX: usize = 20_000;

/// Elle verilen baca değeri.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NodeEdit {
    pub at: P2,
    /// zemin kotu
    pub ground: Option<f64>,
    /// katılan (içme suyunda çekilen) debi, L/s
    pub load: Option<f64>,
    /// çıkış ağzı ya da var olan şebekeye bağlantı
    pub outlet: bool,
    /// deponun su kotu
    pub head: Option<f64>,
    /// bacadan çıkan borunun akar kotu
    pub invert: Option<f64>,
}
/// Altından geçilecek mevcut hat; çizimde kotu yoktur, örtüsünden bulunur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Crossing {
    pub layer: String,
    /// dış çap, mm
    pub d: f64,
    pub cover: f64,
}
impl Default for Crossing {
    fn default() -> Crossing {
        Crossing { layer: String::new(), d: 150.0, cover: 1.2 }
    }
}
/// Elle verilen boru değeri; `at` borunun ortasıdır.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PipeEdit {
    pub at: P2,
    /// iç çap, mm
    pub d: Option<f64>,
    /// eğim, ‰
    pub slope: Option<f64>,
    /// boru yerine pompa: L/s, m; `reverse`: çizim yönünün tersine basar
    pub pump: Option<[f64; 2]>,
    pub reverse: bool,
}

/// Atıksu ya da yağmur suyu şebekesi.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Gravity {
    pub layer: String,
    /// baca adlarının katmanı; boşsa numaralanır
    pub names: String,
    /// bacalar arası en büyük uzaklık, m; 0 ise yalnız çizilenler
    pub spacing: f64,
    /// iç çaplar, mm
    pub sizes: String,
    /// en büyük doluluk, %
    pub fill: f64,
    pub speed: [f64; 2],
    pub cover: f64,
    pub depth: f64,
    /// Manning katsayısı
    pub n: f64,
    /// eğim sınırları, ‰; boşsa çapa göre
    pub slopes: Option<[f64; 2]>,
    /// atıksu
    pub population: f64,
    pub per_head: f64,
    pub industry: f64,
    /// toplama alanı, ha: atıksuda sızma, yağmur suyunda (havza katmanı yoksa) akış
    pub area: f64,
    /// boru boyunca eklenen debi, L/s · 100 m
    pub along: f64,
    /// yağmur suyu: `dakika mm/saat` satırları
    pub rain: String,
    /// giriş süresi, dakika
    pub entry: f64,
    /// akış katsayısı
    pub runoff: f64,
    /// kapalı havza sınırları; içindeki 0–1 arası sayı akış katsayısıdır
    pub basins: String,
    /// hendek: iki yanda çalışma payı ve yatak, m
    pub side: f64,
    pub bed: f64,
    /// en az hendek genişliği, borunun üstündeki kum, yumuşak kayanın başladığı ve iksa gereken derinlik, kaplamada kırım payı, m
    pub width: f64,
    pub sand: f64,
    pub rock: f64,
    pub shore: f64,
    pub paving: f64,
    /// dış çapın iç çapa oranı; bu alan yokken kaydedilmiş projede 1
    pub outer: f64,
    /// bacada düşü, m
    pub drop: f64,
    pub crossings: Vec<Crossing>,
    /// kesişen hatla düşey açıklık, m
    pub clear: f64,
    /// mukayesenin dayandığı keşif metrajı
    pub agreed: Option<BTreeMap<String, f64>>,
    pub nodes: Vec<NodeEdit>,
    pub pipes: Vec<PipeEdit>,
}
impl Gravity {
    fn trench(&self) -> Trench {
        let Gravity { side, width, bed, sand, rock, shore, paving, outer, .. } = *self;
        Trench { side, width, bed, sand, rock, shore, paving, outer }
    }
}
impl Default for Gravity {
    fn default() -> Gravity {
        Gravity {
            layer: String::new(),
            names: String::new(),
            spacing: 0.0,
            sizes: "300 400 500 600 700 800 900 1000 1200 1400 1600 1800 2000".into(),
            fill: 50.0,
            speed: [0.5, 3.5],
            cover: 2.7,
            depth: 6.0,
            n: 0.013,
            slopes: None,
            population: 0.0,
            per_head: 100.0,
            industry: 0.0,
            area: 0.0,
            along: 0.0,
            rain: String::new(),
            entry: 5.0,
            runoff: 0.6,
            basins: String::new(),
            side: 0.3,
            bed: 0.1,
            width: 0.8,
            sand: 0.3,
            rock: 2.5,
            shore: 1.5,
            paving: 0.5,
            outer: 1.0,
            drop: 0.0,
            crossings: vec![],
            clear: 0.3,
            agreed: None,
            nodes: vec![],
            pipes: vec![],
        }
    }
}
/// İçme suyu şebekesi.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Water {
    pub layer: String,
    pub names: String,
    pub sizes: String,
    /// Darcy–Weisbach; değilse Hazen–Williams
    pub darcy: bool,
    /// Hazen–Williams C ya da pürüzlülük, mm
    pub rough: f64,
    pub population: f64,
    pub per_head: f64,
    /// en büyük saatlik debinin ortalamaya oranı
    pub peak: f64,
    /// en küçük ve en büyük işletme basıncı, m
    pub pressure: [f64; 2],
    /// en büyük hız, m/s
    pub speed: f64,
    pub cover: f64,
    pub side: f64,
    pub bed: f64,
    pub nodes: Vec<NodeEdit>,
    pub pipes: Vec<PipeEdit>,
}
impl Default for Water {
    fn default() -> Water {
        Water {
            layer: String::new(),
            names: String::new(),
            sizes: "100 125 150 200 250 300 350 400 500 600 800 1000".into(),
            darcy: false,
            rough: 130.0,
            population: 0.0,
            per_head: 125.0,
            peak: 2.25,
            pressure: [20.0, 60.0],
            speed: 2.0,
            cover: 1.0,
            side: 0.3,
            bed: 0.1,
            nodes: vec![],
            pipes: vec![],
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub sewer: Gravity,
    pub storm: Gravity,
    pub water: Water,
}
impl Default for Settings {
    fn default() -> Settings {
        // yağmur suyu: örtü 1,2 m (Ek-1, 1.3.6); boru daha dolu akabilir
        let storm = Gravity { fill: 80.0, cover: 1.2, speed: [0.5, 5.0], ..Gravity::default() };
        Settings { sewer: Gravity::default(), storm, water: Water::default() }
    }
}

impl Settings {
    fn gravity(&self, net: Net) -> Result<&Gravity, TaskError> {
        match net {
            Net::Sewer => Ok(&self.sewer),
            Net::Storm => Ok(&self.storm),
            Net::Water => Err(TaskError::new("invalid", "")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Net {
    Sewer,
    Storm,
    Water,
}
impl Net {
    fn prefix(self) -> &'static str {
        ["A", "Y", "D"][self as usize]
    }
    /// LandXML ağ türü
    fn kind(self) -> &'static str {
        ["sanitary", "storm", "water"][self as usize]
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Job {
    /// `draw`: planın çizileceği katmanların ön adı
    /// `shift`: baca sürüklenirken eski ve yeni yeri; çizim değişmez
    Solve {
        net: Net,
        settings: Settings,
        draw: Option<String>,
        #[serde(default)]
        shift: Option<[P2; 2]>,
    },
    /// `from` yakınındaki bacadan çıkışa boy kesit; `draw`: sol alt köşesi, katman ön adı, düşey abartı ve satır adları
    Profile {
        net: Net,
        settings: Settings,
        from: P2,
        draw: Option<Place>,
        #[serde(default)]
        shift: Option<[P2; 2]>,
    },
    /// Şebekenin çevresinin eşyükseltileri ve altından geçilecek hatlar
    Around { net: Net, settings: Settings },
    /// Bacayı (çizgilerin köşesini ve adını) çizimde taşır; elle verilen değerlerin yeni yerlerini verir.
    Move { net: Net, settings: Settings, from: P2, to: P2 },
    /// Boy kesit paftası; `path` yoksa yalnız sayfa sayısı
    Sheet { net: Net, settings: Settings, from: P2, plot: Box<pegax_plot::Settings>, words: Box<SheetWords>, path: Option<PathBuf> },
    /// LandXML boru ağı
    Export { net: Net, settings: Settings, name: String, path: PathBuf },
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub at: P2,
    pub layer: String,
    pub vertical: f64,
    /// zemin kotu, akar kotu, derinlik, uzaklık
    pub words: [String; 4],
}

/// Paftanın sözcükleri ve şebekeye özgü satır adları.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SheetWords {
    #[serde(flatten)]
    pub sheet: pegax_plot::Words,
    pub pipe: String,
    pub invert: String,
    pub depth: String,
    pub distance: String,
}

struct Span {
    a: usize,
    b: usize,
    el: El,
    length: f64,
}
struct Layout {
    nodes: Vec<P2>,
    spans: Vec<Span>,
    /// çizgilerin köşesi olan bacalar sürüklenebilir; çizginin ortasında ya da yayın ucundaki sürüklenemez
    loose: Vec<bool>,
}

/// Yakın noktaları birleştiren dizin.
struct Grid {
    cells: HashMap<[i64; 2], Vec<usize>>,
    points: Vec<P2>,
}
impl Grid {
    fn cell(p: P2) -> [i64; 2] {
        p.map(|v| (v / (4.0 * TOL)).floor() as i64)
    }
    fn put(&mut self, p: P2) -> usize {
        let [x, y] = Grid::cell(p);
        for c in (-1..=1).flat_map(|i| (-1..=1).map(move |j| [x + i, y + j])) {
            if let Some(i) = self.cells.get(&c).and_then(|l| l.iter().find(|i| dist(self.points[**i], p) <= TOL)) {
                return *i;
            }
        }
        self.points.push(p);
        self.cells.entry([x, y]).or_default().push(self.points.len() - 1);
        self.points.len() - 1
    }
}

fn layout(land: &Land, layer: &str, spacing: f64, shift: Option<[P2; 2]>) -> Result<Layout, TaskError> {
    if layer.trim().is_empty() {
        return Err(TaskError::new("cad_layer", ""));
    }
    let mut els: Vec<El> = vec![];
    for i in land.ids(layer) {
        for p in prims::of(land.editor.doc(), i as usize) {
            if let Prim::Curve { el, .. } = p {
                let good = el.length() > TOL && el.length().is_finite() && [el.at(0.0), el.at(1.0)].iter().flatten().all(|v| v.is_finite());
                if good && !matches!(el, El::Arc(a) if a.full()) {
                    els.push(el);
                }
            }
        }
    }
    if let Some([from, to]) = shift {
        if !to.iter().all(|v| v.is_finite()) {
            return Err(TaskError::new("invalid", ""));
        }
        let put = |p: P2| if dist(p, from) <= TOL { to } else { p };
        for e in &mut els {
            if let El::Seg(a, b) = *e {
                *e = El::Seg(put(a), put(b));
            }
        }
        els.retain(|e| e.length() > TOL);
    }
    let mut grid = Grid { cells: HashMap::new(), points: vec![] };
    for e in &els {
        grid.put(e.at(0.0));
        grid.put(e.at(1.0));
    }
    // bir çizginin üstünde biten öteki çizgi, orada baca açar
    let mut by_x: Vec<usize> = (0..grid.points.len()).collect();
    by_x.sort_by(|a, b| grid.points[*a][0].total_cmp(&grid.points[*b][0]));
    let mut spans: Vec<Span> = vec![];
    let mut seen: HashMap<[usize; 2], Vec<f64>> = HashMap::new();
    let mut held: HashSet<usize> = HashSet::new();
    for e in &els {
        let l = e.length();
        let mut b = pegax_edit::prims::EMPTY;
        e.grow(&mut b);
        let from = by_x.partition_point(|i| grid.points[*i][0] < b[0] - TOL);
        let mut cuts = vec![0.0, 1.0];
        for &i in by_x[from..].iter().take_while(|i| grid.points[**i][0] <= b[2] + TOL) {
            let p = grid.points[i];
            if p[1] >= b[1] - TOL && p[1] <= b[3] + TOL {
                let t = e.nearest(p);
                if dist(e.at(t), p) <= TOL && t * l > TOL && (1.0 - t) * l > TOL {
                    cuts.push(t);
                }
            }
        }
        cuts.sort_by(f64::total_cmp);
        for w in cuts.clone().windows(2) {
            let n = if spacing > 0.0 { ((w[1] - w[0]) * l / spacing - 1e-9).ceil().max(1.0) as usize } else { 1 };
            if grid.points.len() + n > MAX {
                return Err(TaskError::new("util_many", MAX));
            }
            for k in 0..n {
                let at = |k: usize| w[0] + (w[1] - w[0]) * k as f64 / n as f64;
                let el = e.part(at(k), at(k + 1));
                let (a, b) = (grid.put(el.at(0.0)), grid.put(el.at(1.0)));
                let length = el.length();
                let arc = matches!(e, El::Arc(_));
                held.extend((arc || at(k) > 0.0).then_some(a));
                held.extend((arc || at(k + 1) < 1.0).then_some(b));
                // iki kez çizilmiş boru bir kez alınır
                let twins = seen.entry([a.min(b), a.max(b)]).or_default();
                if a != b && twins.iter().all(|v| (v - length).abs() > TOL) {
                    twins.push(length);
                    spans.push(Span { a, b, el, length });
                }
            }
        }
    }
    if spans.is_empty() {
        return Err(TaskError::new("cad_empty", layer.trim()));
    }
    let loose = (0..grid.points.len()).map(|i| !held.contains(&i)).collect();
    Ok(Layout { nodes: grid.points, spans, loose })
}

fn sizes(text: &str) -> Result<Vec<f64>, TaskError> {
    let v: Option<Vec<f64>> = words(text).into_iter().map(|w| number(w).filter(|v| (10.0..=10_000.0).contains(v))).collect();
    let mut v = v.filter(|v| !v.is_empty()).ok_or(TaskError::new("util_sizes", ""))?;
    v.sort_by(f64::total_cmp);
    v.dedup();
    Ok(v.into_iter().map(|d| d / 1000.0).collect())
}
fn within(v: f64, a: f64, b: f64) -> bool {
    (a..=b).contains(&v)
}

/// Çizimden ve araziden okunan şebeke.
struct Base {
    layout: Layout,
    names: Vec<String>,
    /// bacanın adını veren yazı
    texts: Vec<Option<u32>>,
    ground: Vec<Option<f64>>,
    node_edits: Vec<Option<NodeEdit>>,
    pipe_edits: Vec<Option<PipeEdit>>,
}
impl Base {
    fn new(
        land: &Land,
        terrain: &Terrain,
        net: Net,
        [layer, names]: [&str; 2],
        (spacing, shift): (f64, Option<[P2; 2]>),
        nodes: &[NodeEdit],
        pipes: &[PipeEdit],
    ) -> Result<Base, TaskError> {
        let numbers = |v: &[Option<f64>]| v.iter().flatten().all(|x| x.is_finite());
        let good = nodes.iter().all(|e| numbers(&[e.ground, e.load, e.head, e.invert]))
            && pipes.iter().all(|e| {
                numbers(&[e.d, e.slope])
                    && e.d.is_none_or(|d| within(d, 10.0, 10_000.0))
                    && e.slope.is_none_or(|s| within(s, 0.0, 1000.0))
                    && e.pump.is_none_or(|p| p[0] > 0.0 && p[1] > 0.0)
            });
        if !good {
            return Err(TaskError::new("invalid", ""));
        }
        let old = shift.map(|_| layout(land, layer, spacing, None)).transpose()?;
        let layout = layout(land, layer, spacing, shift)?;
        // sürüklenirken elle verilen değerler eski yerlerinde aranır, sırası aynı olan bacaya ve boruya taşınır
        let old = old.filter(|o| o.nodes.len() == layout.nodes.len() && o.spans.len() == layout.spans.len());
        let place = old.as_ref().unwrap_or(&layout);
        let near = |of: &mut dyn Iterator<Item = P2>, p: P2, most: f64| {
            of.enumerate().map(|(i, q)| (dist(p, q), i)).filter(|d| d.0 <= most).min_by(|a, b| a.0.total_cmp(&b.0)).map(|d| d.1)
        };
        let mut node_edits = vec![None; layout.nodes.len()];
        for e in nodes {
            if let Some(i) = near(&mut place.nodes.iter().copied(), e.at, SAME) {
                node_edits[i] = Some(NodeEdit { at: layout.nodes[i], ..e.clone() });
            }
        }
        let mut pipe_edits = vec![None; layout.spans.len()];
        for e in pipes {
            if let Some(i) = near(&mut place.spans.iter().map(|s| s.el.at(0.5)), e.at, SAME) {
                pipe_edits[i] = Some(PipeEdit { at: layout.spans[i].el.at(0.5), ..e.clone() });
            }
        }
        let mut named: Vec<Option<String>> = vec![None; layout.nodes.len()];
        let mut from_text = vec![None; layout.nodes.len()];
        if !names.trim().is_empty() {
            // yakın çiftten başlayarak: her yazı bir bacanın
            let mut texts = land.texts(names);
            // sürüklenen bacanın adı onunla gider: yazılar eski yerlerine göre dağıtılır
            if let Some([from, to]) = shift {
                let near = |t: &(u32, P2, String)| layout.nodes.iter().chain([&from]).all(|p| dist(*p, t.1) >= dist(from, t.1));
                if let Some(t) = texts
                    .iter_mut()
                    .filter(|t| dist(t.1, from) <= NAME && near(t))
                    .min_by(|a, b| dist(a.1, from).total_cmp(&dist(b.1, from)))
                {
                    t.1 = [t.1[0] + to[0] - from[0], t.1[1] + to[1] - from[1]];
                }
            }
            let mut by_x: Vec<usize> = (0..layout.nodes.len()).collect();
            by_x.sort_by(|a, b| layout.nodes[*a][0].total_cmp(&layout.nodes[*b][0]));
            let mut pairs = vec![];
            for (t, (_, p, _)) in texts.iter().enumerate() {
                let from = by_x.partition_point(|i| layout.nodes[*i][0] < p[0] - NAME);
                let near = by_x[from..].iter().take_while(|i| layout.nodes[**i][0] <= p[0] + NAME);
                pairs.extend(near.map(|i| (dist(*p, layout.nodes[*i]), t, *i)).filter(|d| d.0 <= NAME));
            }
            pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut used = vec![false; texts.len()];
            for (_, t, i) in pairs {
                if !used[t] && named[i].is_none() {
                    used[t] = true;
                    named[i] = Some(texts[t].2.clone());
                    from_text[i] = Some(texts[t].0);
                }
            }
        }
        // adlar tek olsun
        let mut taken: HashMap<String, usize> = HashMap::new();
        for n in named.iter_mut().flatten() {
            let k = taken.entry(n.clone()).or_default();
            *k += 1;
            if *k > 1 {
                *n = format!("{n}({k})");
            }
        }
        let mut next = 0;
        let names = named
            .into_iter()
            .map(|n| {
                n.unwrap_or_else(|| loop {
                    next += 1;
                    let n = format!("{}{next}", net.prefix());
                    if !taken.contains_key(&n) {
                        break n;
                    }
                })
            })
            .collect();
        let at = |p: P2| terrain.at(p[0], p[1]).map(|s| s.z).filter(|z| z.is_finite());
        let given = |i: usize| node_edits[i].as_ref().and_then(|e: &NodeEdit| e.ground);
        let ground = layout.nodes.iter().enumerate().map(|(i, p)| given(i).or_else(|| at(*p))).collect();
        Ok(Base { layout, names, texts: from_text, ground, node_edits, pipe_edits })
    }
    fn nearest(&self, p: P2) -> usize {
        let away = |i: usize| dist(self.layout.nodes[i], p);
        (0..self.layout.nodes.len()).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0)
    }
    fn missing(&self) -> Vec<usize> {
        (0..self.ground.len()).filter(|i| self.ground[*i].is_none()).collect()
    }
    fn load(&self, i: usize) -> f64 {
        self.node_edits[i].as_ref().and_then(|e| e.load).unwrap_or(0.0) / 1000.0
    }
    /// Boru boyunca zemin; kotu elle verilen uçta arazi başka bir yüzeydir, araya karışmaz.
    fn between(&self, k: usize, terrain: &Terrain) -> Vec<[f64; 2]> {
        let s = &self.layout.spans[k];
        if [s.a, s.b].iter().any(|i| self.node_edits[*i].as_ref().is_some_and(|e| e.ground.is_some())) {
            return vec![];
        }
        let n = ((s.length / STEP).ceil() as usize).clamp(1, 200);
        let at = |i: usize| {
            let t = i as f64 / n as f64;
            let p = s.el.at(t);
            Some([t, terrain.at(p[0], p[1])?.z]).filter(|v| v[1].is_finite())
        };
        (1..n).filter_map(at).collect()
    }
    fn node_json(&self, i: usize) -> Value {
        json!({ "name": self.names[i], "at": self.layout.nodes[i], "ground": self.ground[i], "load": self.load(i) * 1000.0, "loose": self.layout.loose[i] })
    }
    fn pipe_json(&self, k: usize) -> Value {
        let s = &self.layout.spans[k];
        let line: Vec<P2> = match s.el {
            El::Seg(a, b) => vec![a, b],
            El::Arc(a) => {
                let n = ((a.sweep.abs() / 0.1).ceil() as usize).max(2);
                (0..=n).map(|i| s.el.at(i as f64 / n as f64)).collect()
            }
        };
        json!({ "ends": [s.a, s.b], "at": s.el.at(0.5), "line": line, "length": s.length })
    }
}
fn merge(mut a: Value, b: Value) -> Value {
    if let (Some(a), Value::Object(b)) = (a.as_object_mut(), b) {
        a.extend(b);
    }
    a
}
/// Çapa göre boylar (`[çap mm, m]`) ve hendeğin metrajı.
fn bill(rows: impl Iterator<Item = (f64, f64, Works)>) -> Value {
    let mut lengths = BTreeMap::new();
    let w: Works = rows
        .map(|(d, l, w)| {
            *lengths.entry((d * 1000.0).round() as i64).or_insert(0.0) += l;
            w
        })
        .sum();
    json!({
        "lengths": lengths.into_iter().collect::<Vec<(i64, f64)>>(), "cut": w.cut, "bore": w.bore, "soil": w.soil, "rock": w.rock, "sand": w.sand,
        "fill": w.fill, "shore": w.shore, "paving": w.paving,
    })
}

/// Serbest yüzeyli şebekenin çözümü.
struct Solved {
    base: Base,
    nodes: Vec<Manhole>,
    reaches: Vec<Reach>,
    routes: gravity::Routes,
    pipes: Vec<gravity::Pipe>,
    /// evsel pik, endüstriyel pik, sızma (m³/s); yağmur suyunda alan (ha) ve ortalama akış katsayısı
    source: Vec<f64>,
    /// boru başına, mevcut hatlarla kesişmeler
    crossings: Vec<Vec<Meet>>,
}
/// Mevcut hatla kesişme.
#[derive(Clone, Copy, Debug)]
struct Meet {
    /// ayarlardaki sırası
    of: usize,
    /// boruda çizim yönündeki yeri, 0–1
    t: f64,
    /// hattın üst ve alt kotu
    top: f64,
    bottom: f64,
}
impl Solved {
    /// Kesişmenin yeri, akış yönünde uzaklığı ve boruyla arasındaki açıklık.
    fn meets(&self, k: usize, g: &Gravity) -> Vec<Value> {
        let (p, r) = (&self.pipes[k], &self.reaches[k]);
        let one = |m: &Meet| {
            let s = r.length * if p.back { 1.0 - m.t } else { m.t };
            let crown = p.up - p.slope * s + p.d + gravity::wall(p.d, g.outer);
            let at = self.base.layout.spans[k].el.at(m.t);
            json!({ "of": m.of, "at": at, "s": s, "top": m.top, "bottom": m.bottom, "gap": m.bottom - crown })
        };
        self.crossings[k].iter().map(one).collect()
    }
    /// Bacadan çıkan akar kotu; çıkış ağzında gelen boruların en alçağı.
    fn invert(&self, i: usize) -> f64 {
        let ends = self.pipes.iter().filter_map(|p| if p.from == i { Some(p.up) } else { (p.to == i).then_some(p.down) });
        ends.fold(f64::INFINITY, f64::min)
    }
    fn inverts(&self) -> Vec<f64> {
        let mut v = vec![f64::INFINITY; self.nodes.len()];
        for p in &self.pipes {
            v[p.from] = v[p.from].min(p.up);
            v[p.to] = v[p.to].min(p.down);
        }
        v
    }
}
fn flags(f: &Flags) -> Vec<&'static str> {
    let all = [
        (f.over, "over"),
        (f.slow, "slow"),
        (f.fast, "fast"),
        (f.shallow, "shallow"),
        (f.deep, "deep"),
        (f.slope, "slope"),
        (f.cover, "cover"),
        (f.clash, "clash"),
        (f.step, "step"),
    ];
    all.into_iter().filter(|f| f.0).map(|f| f.1).collect()
}
/// Şebekenin zemin kotu bulunamayan bacaları varsa yalnız çizgileri döner.
enum Gravitated {
    Done(Box<Solved>),
    Bare(Base),
}

/// Ekranda çizilen mevcut hat sayısı.
const SHOWN: usize = 2000;

fn bounds(e: &El) -> [f64; 4] {
    let mut b = prims::EMPTY;
    e.grow(&mut b);
    b
}

/// Mevcut hatların borularla kesiştiği yerler; zemini okunamayan yer atlanır, `Base` zaten kotsuz bacayı bildirir.
fn crossings(land: &Land, terrain: &Terrain, g: &Gravity, base: &Base) -> Vec<Vec<Meet>> {
    let spans = &base.layout.spans;
    let mut out = vec![vec![]; spans.len()];
    let boxes: Vec<_> = spans.iter().map(|s| bounds(&s.el)).collect();
    for (of, c) in
        g.crossings.iter().enumerate().filter(|(_, c)| !c.layer.trim().is_empty() && !c.layer.trim().eq_ignore_ascii_case(g.layer.trim()))
    {
        for i in land.ids(&c.layer) {
            for p in prims::of(land.editor.doc(), i as usize) {
                let Prim::Curve { el, .. } = p else { continue };
                let b = bounds(&el);
                for (k, s) in spans.iter().enumerate() {
                    let q = &boxes[k];
                    if q[0] > b[2] || q[2] < b[0] || q[1] > b[3] || q[3] < b[1] {
                        continue;
                    }
                    for (t, u) in s.el.meets(&el) {
                        let at = s.el.at(t);
                        let ground = terrain.at(at[0], at[1]).map(|v| v.z).filter(|z| z.is_finite());
                        // köşesinden geçen hat, iki kenarında da bulunur
                        let new = out[k].iter().all(|m: &Meet| (m.t - t).abs() * s.length > TOL);
                        if let (true, true, true, Some(z)) = (within(t, 0.0, 1.0), within(u, 0.0, 1.0), new, ground) {
                            let top = z - c.cover;
                            out[k].push(Meet { of, t, top, bottom: top - c.d / 1000.0 });
                        }
                    }
                }
            }
        }
    }
    out
}

fn gravitate(land: &mut Land, terrain: &Terrain, net: Net, g: &Gravity, shift: Option<[P2; 2]>) -> Result<Gravitated, TaskError> {
    let good = within(g.spacing, 0.0, 1e4)
        && (g.spacing == 0.0 || g.spacing >= 1.0)
        && within(g.fill, 5.0, 93.0)
        && g.speed[0] >= 0.0
        && g.speed[0] < g.speed[1]
        && g.speed[1] <= 50.0
        && within(g.cover, 0.0, 50.0)
        && within(g.depth, 0.1, 100.0)
        && within(g.n, 0.005, 0.1)
        && g.slopes.is_none_or(|s| s[0] > 0.0 && s[0] < s[1] && s[1] <= 1000.0)
        && [g.population, g.per_head, g.industry, g.area].iter().all(|v| within(*v, 0.0, 1e9))
        && within(g.entry, 0.1, 1440.0)
        && within(g.runoff, 0.0, 1.0)
        && [g.side, g.bed, g.width, g.sand, g.shore, g.paving, g.clear].iter().all(|v| within(*v, 0.0, 10.0))
        && within(g.rock, 0.0, 100.0)
        && within(g.along, 0.0, 1e6)
        && within(g.outer, 1.0, 2.0)
        && within(g.drop, 0.0, 2.0)
        && g.crossings.iter().all(|c| within(c.d, 0.0, 10_000.0) && within(c.cover, 0.0, 50.0));
    if !good {
        return Err(TaskError::new("invalid", ""));
    }
    let sizes = sizes(&g.sizes)?;
    let rain = if net == Net::Storm { Some(rain(&g.rain)?) } else { None };
    let base = Base::new(land, terrain, net, [&g.layer, &g.names], (g.spacing, shift), &g.nodes, &g.pipes)?;
    if !base.missing().is_empty() {
        return Ok(Gravitated::Bare(base));
    }
    let nodes: Vec<Manhole> = base
        .ground
        .iter()
        .enumerate()
        .map(|(i, z)| Manhole { ground: z.unwrap_or(0.0), invert: base.node_edits[i].as_ref().and_then(|e| e.invert), q: base.load(i) })
        .collect();
    let crossings = crossings(land, terrain, g, &base);
    let whole: f64 = base.layout.spans.iter().map(|s| s.length).sum();
    let edit = |k: usize| base.pipe_edits[k].as_ref();
    let mut reaches: Vec<Reach> = (0..base.layout.spans.len())
        .map(|k| {
            let s = &base.layout.spans[k];
            Reach {
                a: s.a,
                b: s.b,
                length: s.length,
                ground: base.between(k, terrain),
                d: edit(k).and_then(|e| e.d).map(|d| d / 1000.0),
                slope: edit(k).and_then(|e| e.slope).map(|s| s / 1000.0),
                under: crossings[k].iter().map(|m| [m.t, m.bottom - g.clear]).collect(),
                q: g.along / 1000.0 * s.length / 100.0,
                ..Default::default()
            }
        })
        .collect();
    let source = if net == Net::Storm {
        let (area, ca) = if g.basins.trim().is_empty() {
            reaches.iter_mut().for_each(|r| r.ca = g.area * g.runoff * r.length / whole);
            (g.area, g.area * g.runoff)
        } else {
            basins(land, g, &base.layout, &mut reaches)?
        };
        vec![area, if area > 0.0 { ca / area } else { 0.0 }]
    } else {
        // birim boya düşen debi
        let q = Sewage { population: g.population, use_per_head: g.per_head, industry: g.industry, area: g.area }.peak();
        let sum: f64 = q.iter().sum();
        reaches.iter_mut().for_each(|r| r.q += sum * r.length / whole);
        q.to_vec()
    };
    let outlets: Vec<usize> = (0..nodes.len()).filter(|i| base.node_edits[*i].as_ref().is_some_and(|e| e.outlet)).collect();
    let routes = gravity::routes(&nodes, &reaches, &outlets);
    let slopes = g.slopes.map(|s| s.map(|v| v / 1000.0));
    let rules =
        Rules { sizes, fill: g.fill / 100.0, speed: g.speed, cover: g.cover, depth: g.depth, n: g.n, slopes, outer: g.outer, drop: g.drop };
    let pipes = gravity::design(&nodes, &reaches, &routes, &rules, rain.as_ref().map(|r| (r, g.entry)));
    Ok(Gravitated::Done(Box::new(Solved { base, nodes, reaches, routes, pipes, source, crossings })))
}
fn rain(text: &str) -> Result<Rain, TaskError> {
    let mut v = vec![];
    for (i, l) in text.lines().enumerate() {
        match words(l)[..] {
            [] => {}
            [t, q] => v.push([number(t), number(q)].map(|x| x.unwrap_or(f64::NAN))),
            _ => return Err(TaskError::new("util_rain", i + 1)),
        }
        if v.last().is_some_and(|p| p.iter().any(|x| x.is_nan())) {
            return Err(TaskError::new("util_rain", i + 1));
        }
    }
    Rain::new(v).ok_or(TaskError::new("util_rain", ""))
}
/// Havzaları en yakın boruya bağlar; toplam alan (ha) ve C·A.
fn basins(land: &mut Land, g: &Gravity, layout: &Layout, reaches: &mut [Reach]) -> Result<(f64, f64), TaskError> {
    let shapes: Vec<(u32, Shape, f64)> = land.closed(&g.basins);
    if shapes.is_empty() {
        return Err(TaskError::new("cad_empty", g.basins.trim()));
    }
    let texts: Vec<(P2, f64)> =
        land.texts(&g.basins).into_iter().filter_map(|t| Some((t.1, number(&t.2).filter(|c| *c <= 1.0)?))).collect();
    let (mut area, mut sum) = (0.0, 0.0);
    for (_, s, a) in &shapes {
        let c = texts.iter().find(|t| s.contains(t.0)).map_or(g.runoff, |t| t.1);
        let p = s.centroid();
        let away = |k: usize| {
            let e = &layout.spans[k].el;
            dist(e.at(e.nearest(p)), p)
        };
        let k = (0..reaches.len()).min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap_or(0);
        let ha = a / 10_000.0;
        reaches[k].ca += c * ha;
        area += ha;
        sum += c * ha;
    }
    Ok((area, sum))
}

/// Çözüm olmadan da tıklanan yer bulunabilsin: çizgiler ve kotsuz bacalar.
fn bare(b: &Base, fault: Option<TaskError>) -> Value {
    let nodes: Vec<Value> = (0..b.names.len()).map(|i| b.node_json(i)).collect();
    let pipes: Vec<Value> = (0..b.layout.spans.len()).map(|k| b.pipe_json(k)).collect();
    json!({ "solved": false, "nodes": nodes, "pipes": pipes, "missing": b.missing().len(), "fault": fault })
}
fn gravity_json(s: &Solved, g: &Gravity) -> Value {
    let inverts = s.inverts();
    let nodes: Vec<Value> = (0..s.nodes.len())
        .map(|i| {
            let depth = s.nodes[i].ground - inverts[i];
            merge(s.base.node_json(i), json!({ "invert": inverts[i], "depth": depth, "outlet": s.routes.outlets.contains(&i) }))
        })
        .collect();
    let pipes: Vec<Value> = s
        .pipes
        .iter()
        .enumerate()
        .map(|(k, p)| {
            merge(
                s.base.pipe_json(k),
                json!({
                    "from": p.from, "to": p.to, "d": p.d * 1000.0, "slope": p.slope * 1000.0, "up": p.up, "down": p.down, "q": p.q * 1000.0,
                    "cover": p.cover, "crossings": s.meets(k, g), "fill": p.fill * 100.0, "v": p.v, "qFull": p.q_full * 1000.0, "vFull": p.v_full, "time": p.time, "flags": flags(&p.flags),
                }),
            )
        })
        .collect();
    let out: f64 = s.pipes.iter().filter(|p| s.routes.outlets.contains(&p.to)).map(|p| p.q).sum();
    let volume = |(p, r): (&gravity::Pipe, &Reach)| (p.d, r.length, gravity::trench(p, r, &s.nodes, &g.trench()));
    let bill = bill(s.pipes.iter().zip(&s.reaches).map(volume));
    let deep: f64 = s.nodes.iter().zip(&inverts).map(|(n, z)| n.ground - z).sum();
    let bill = merge(bill, json!({ "manholes": s.nodes.len(), "deep": deep }));
    json!({ "solved": true, "nodes": nodes, "pipes": pipes, "missing": 0, "out": out * 1000.0, "source": s.source, "bill": bill })
}

struct Pressed {
    base: Base,
    nodes: Vec<pressure::Node>,
    pipes: Vec<pressure::Pipe>,
    state: pressure::State,
}
enum Watered {
    Done(Box<Pressed>),
    /// çözülemedi: nedeni (yoksa zemin kotu eksik); düğümler yine seçilebilir
    Bare(Box<Base>, Option<TaskError>),
}
fn press(land: &Land, terrain: &Terrain, w: &Water, shift: Option<[P2; 2]>) -> Result<Watered, TaskError> {
    let good = if w.darcy { within(w.rough, 1e-5, 50.0) } else { within(w.rough, 20.0, 200.0) }
        && [w.population, w.per_head].iter().all(|v| within(*v, 0.0, 1e9))
        && within(w.peak, 0.1, 20.0)
        && within(w.pressure[0], 0.0, w.pressure[1])
        && w.pressure[1] <= 1000.0
        && within(w.speed, 0.1, 20.0)
        && within(w.cover, 0.0, 50.0)
        && [w.side, w.bed].iter().all(|v| within(*v, 0.0, 10.0));
    if !good {
        return Err(TaskError::new("invalid", ""));
    }
    let sizes = sizes(&w.sizes)?;
    let base = Base::new(land, terrain, Net::Water, [&w.layer, &w.names], (0.0, shift), &w.nodes, &w.pipes)?;
    if !base.missing().is_empty() {
        return Ok(Watered::Bare(Box::new(base), None));
    }
    let edit = |k: usize| base.pipe_edits[k].as_ref();
    let pump = |k: usize| edit(k).and_then(|e| e.pump);
    let spans = &base.layout.spans;
    let whole: f64 = (0..spans.len()).filter(|k| pump(*k).is_none()).map(|k| spans[k].length).sum();
    let total = w.population * w.per_head * w.peak / 86_400.0 / 1000.0;
    let mut nodes: Vec<pressure::Node> = (0..base.names.len())
        .map(|i| pressure::Node { demand: base.load(i), fixed: base.node_edits[i].as_ref().and_then(|e| e.head) })
        .collect();
    // boru boyunca çekilen debi iki uca yarı yarıya
    for (k, s) in spans.iter().enumerate() {
        if pump(k).is_none() {
            let q = total * s.length / whole / 2.0;
            nodes[s.a].demand += q;
            nodes[s.b].demand += q;
        }
    }
    if nodes.iter().all(|n| n.fixed.is_none()) {
        return Ok(Watered::Bare(Box::new(base), Some(TaskError::new("util_no_tank", ""))));
    }
    let (law, rough) = if w.darcy { (Law::DarcyWeisbach, w.rough / 1000.0) } else { (Law::HazenWilliams, w.rough) };
    let pipes: Vec<pressure::Pipe> = (0..spans.len())
        .map(|k| {
            let s = &spans[k];
            match pump(k) {
                Some([q, head]) => {
                    let (a, b) = if edit(k).is_some_and(|e| e.reverse) { (s.b, s.a) } else { (s.a, s.b) };
                    pressure::Pipe { a, b, link: Link::Pump { q: q / 1000.0, head } }
                }
                None => {
                    let d = edit(k).and_then(|e| e.d).map_or(sizes[0], |d| d / 1000.0);
                    pressure::Pipe { a: s.a, b: s.b, link: Link::Pipe { length: s.length, d, rough, minor: 0.0 } }
                }
            }
        })
        .collect();
    let choose: Vec<bool> = (0..spans.len()).map(|k| pump(k).is_none() && edit(k).is_none_or(|e| e.d.is_none())).collect();
    let ground: Vec<f64> = base.ground.iter().map(|g| g.unwrap_or(0.0)).collect();
    let (pipes, state) = match pressure::design(&nodes, &ground, &pipes, law, &choose, &sizes, [w.speed, w.pressure[0]]) {
        Ok(r) => r,
        Err(f) => {
            let e = match f {
                pressure::Fault::Unsupplied(i) => TaskError::new("util_unsupplied", &base.names[i]),
                pressure::Fault::Invalid => TaskError::new("invalid", ""),
                pressure::Fault::Diverged => TaskError::new("util_diverged", ""),
            };
            return Ok(Watered::Bare(Box::new(base), Some(e)));
        }
    };
    Ok(Watered::Done(Box::new(Pressed { base, nodes, pipes, state })))
}
fn water_json(s: &Pressed, w: &Water) -> Value {
    let nodes: Vec<Value> = (0..s.nodes.len())
        .map(|i| {
            let p = s.state.head[i] - s.base.ground[i].unwrap_or(0.0);
            let tank = s.nodes[i].fixed.is_some();
            let flag = if tank {
                None
            } else if p < w.pressure[0] - 1e-6 {
                Some("low")
            } else {
                (p > w.pressure[1] + 1e-6).then_some("high")
            };
            merge(
                s.base.node_json(i),
                json!({ "head": s.state.head[i], "pressure": p, "tank": tank, "demand": s.nodes[i].demand * 1000.0, "flag": flag }),
            )
        })
        .collect();
    let mut rows = vec![];
    let trench = Trench { side: w.side, width: 0.0, bed: w.bed, sand: 0.0, rock: 0.0, shore: f64::INFINITY, paving: 0.0, outer: 1.0 };
    let pipes: Vec<Value> = (0..s.pipes.len())
        .map(|k| {
            let (p, q) = (&s.pipes[k], s.state.q[k]);
            let (from, to) = if q >= -STILL { (p.a, p.b) } else { (p.b, p.a) };
            let loss = s.state.head[from] - s.state.head[to];
            let own = match p.link {
                Link::Pipe { length, d, .. } => {
                    let v = pressure::velocity(q, d);
                    let depth = w.cover + d + w.bed;
                    rows.push((d, length, trench.works(d, &[[0.0, depth], [length, depth]])));
                    let flags = if v > w.speed * (1.0 + 1e-9) { vec!["fast"] } else { vec![] };
                    json!({ "d": d * 1000.0, "v": v, "loss": loss, "unit": loss / length * 1000.0, "pump": false, "flags": flags })
                }
                Link::Pump { .. } => json!({ "pump": true, "loss": loss, "flags": [] }),
            };
            merge(s.base.pipe_json(k), merge(json!({ "from": from, "to": to, "q": q.abs() * 1000.0 }), own))
        })
        .collect();
    let out: f64 = s.nodes.iter().filter(|n| n.fixed.is_none()).map(|n| n.demand).sum();
    json!({ "solved": true, "nodes": nodes, "pipes": pipes, "missing": 0, "out": out * 1000.0, "source": [], "bill": bill(rows.into_iter()) })
}

fn on(layer: &str, part: &str, mut e: Entity) -> Entity {
    e.layer = Some(format!("{}_{part}", layer.trim()));
    e
}
/// Plan: borular akış yönünde (akar kotlarıyla), bacalar, yazılar.
struct Plan<'a> {
    layer: &'a str,
    out: Vec<Entity>,
}
impl Plan<'_> {
    fn pipe(&mut self, el: El, back: bool, z: [f64; 2], label: &str) {
        let el = if back {
            match el {
                El::Seg(a, b) => El::Seg(b, a),
                El::Arc(a) => El::Arc(prims::Arc { start: a.start + a.sweep, sweep: -a.sweep, ..a }),
            }
        } else {
            el
        };
        let n = if let El::Arc(a) = el { ((a.sweep.abs() / 0.1).ceil() as usize).max(2) } else { 1 };
        let point = |i: usize| {
            let t = i as f64 / n as f64;
            let p = el.at(t);
            [p[0], p[1], z[0] + (z[1] - z[0]) * t, 0.0]
        };
        let v: Vec<[f64; 4]> = (0..=n).map(point).collect();
        self.out.extend(pegax_edit::path(&v, false).map(|e| on(self.layer, "BORU", e)));
        let (a, b, m) = (el.at(0.49), el.at(0.51), el.at(0.5));
        let l = dist(a, b).max(1e-9);
        let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
        // soldan sağa okunur, akış yönünü ok gösterir
        let flip = u[0] < -1e-9 || (u[0].abs() <= 1e-9 && u[1] < 0.0);
        let r = if flip { [-u[0], -u[1]] } else { u };
        let long = el.length();
        let h = (long / (0.9 * label.chars().count().max(1) as f64)).clamp(0.3, 1.5);
        let at = [m[0] - r[1] * 0.4 * h, m[1] + r[0] * 0.4 * h, 0.0];
        self.out.push(on(self.layer, "BORU_YAZI", pegax_edit::text(at, h, to_degrees(atan2(r[1], r[0])), label, [1, 1])));
        let k = h * 1.2;
        let tip = |side: f64| [m[0] - u[0] * k - u[1] * side * k / 3.0, m[1] - u[1] * k + u[0] * side * k / 3.0, 0.0, 0.0];
        self.out.extend(pegax_edit::path(&[tip(1.0), [m[0], m[1], 0.0, 0.0], tip(-1.0)], false).map(|e| on(self.layer, "AKIS", e)));
    }
    fn node(&mut self, p: P2, lines: &[String]) {
        let circle = pegax_model::Entity::new(pegax_model::Kind::Circle, vec![p[0], p[1], 0.0, 0.5], vec![]);
        self.out.push(on(self.layer, "BACA", circle));
        for (i, l) in lines.iter().enumerate() {
            let at = [p[0] + 0.9, p[1] + 0.9 + 1.5 * (lines.len() - 1 - i) as f64, 0.0];
            self.out.push(on(self.layer, "BACA_YAZI", pegax_edit::text(at, 1.0, 0.0, l, [0, 0])));
        }
    }
}

/// Bir bacadan çıkışa uzanan yol: boruların sırası.
fn down(s: &Solved, start: usize) -> Vec<usize> {
    // bacadan ayrılan halka kolu değil, suyun gittiği boru izlenir; bacadan su çıkmıyorsa orada başlayan kol
    let first = s.routes.next[start].or_else(|| s.pipes.iter().position(|p| p.from == start));
    let mut out = vec![];
    let mut at = first;
    while let Some(k) = at {
        out.push(k);
        at = s.routes.next[s.pipes[k].to];
        if out.len() > s.pipes.len() {
            break;
        }
    }
    out
}
fn profile(s: &Solved, start: usize, g: &Gravity) -> Value {
    let way = down(s, start);
    let mut crossings = vec![];
    let node = |i: usize| json!({ "at": s.base.layout.nodes[i], "name": s.base.names[i], "ground": s.nodes[i].ground, "given": s.nodes[i].invert });
    let (mut nodes, mut pipes, mut ground, mut at) = (vec![], vec![], vec![], 0.0);
    for &k in &way {
        let (p, r) = (&s.pipes[k], &s.reaches[k]);
        if nodes.is_empty() {
            nodes.push(merge(node(p.from), json!({ "s": 0.0, "invert": s.invert(p.from).min(p.up) })));
            ground.push([0.0, s.nodes[p.from].ground]);
        }
        let mut line: Vec<[f64; 2]> = r.ground.iter().map(|[t, z]| [at + r.length * if p.back { 1.0 - t } else { *t }, *z]).collect();
        line.sort_by(|a, b| a[0].total_cmp(&b[0]));
        ground.append(&mut line);
        crossings.extend(s.meets(k, g).into_iter().map(|m| {
            let near = m["s"].as_f64().unwrap_or(0.0);
            merge(m, json!({ "s": at + near }))
        }));
        pipes.push(
            json!({ "s": [at, at + r.length], "up": p.up, "down": p.down, "d": p.d, "slope": p.slope * 1000.0, "water": p.fill * p.d }),
        );
        at += r.length;
        ground.push([at, s.nodes[p.to].ground]);
        nodes.push(merge(node(p.to), json!({ "s": at, "invert": s.invert(p.to).min(p.down) })));
    }
    json!({ "nodes": nodes, "pipes": pipes, "ground": ground, "crossings": crossings, "length": at })
}
/// Boy kesit paftasının girdisi.
fn sheet(s: &Solved, start: usize, g: &Gravity) -> pegax_plot::section::Profile {
    let (mut d, mut at) = (pegax_plot::section::Profile::default(), 0.0);
    for k in down(s, start) {
        let (p, r) = (&s.pipes[k], &s.reaches[k]);
        if d.names.is_empty() {
            d.names.push((0.0, s.base.names[p.from].clone()));
            d.stations.push(0.0);
            d.ground.push([0.0, s.nodes[p.from].ground]);
        }
        let mut line: Vec<[f64; 2]> = r.ground.iter().map(|[t, z]| [at + r.length * if p.back { 1.0 - t } else { *t }, *z]).collect();
        line.sort_by(|a, b| a[0].total_cmp(&b[0]));
        d.ground.append(&mut line);
        d.crossings.extend(s.crossings[k].iter().map(|m| [at + r.length * if p.back { 1.0 - m.t } else { m.t }, m.bottom, m.top]));
        let end = at + r.length;
        d.design.extend([[at, p.up], [end, p.down]]);
        d.pipes.push(pegax_plot::section::Tube {
            ends: [at, end],
            inverts: [p.up, p.down],
            d: p.d,
            wall: gravity::wall(p.d, g.outer),
            slope: p.slope,
        });
        at = end;
        d.stations.push(at);
        d.names.push((at, s.base.names[p.to].clone()));
        d.ground.push([at, s.nodes[p.to].ground]);
    }
    d
}
/// Boy kesiti çizim olarak: zemin, borunun akarı ve tepesi, bacalar ve altında cetvel.
fn draw_profile(s: &Solved, start: usize, p: &Place) -> Vec<Entity> {
    let way = down(s, start);
    let mut out = vec![];
    let ground = |i: usize| s.nodes[i].ground;
    let low = way.iter().map(|k| s.pipes[*k].down.min(s.pipes[*k].up)).fold(f64::INFINITY, f64::min);
    let base = (low - 2.0).floor();
    // cetvel, kesitin altında dört satır; yazı 1/500'de 2,5 mm
    const ROW: f64 = 8.0;
    let h = 1.25;
    let foot = p.at[1] + 4.0 * ROW;
    let xy = |d: f64, z: f64| [p.at[0] + d, foot + (z - base) * p.vertical, 0.0, 0.0];
    let line = |out: &mut Vec<Entity>, part: &str, v: &[[f64; 4]]| out.extend(pegax_edit::path(v, false).map(|e| on(&p.layer, part, e)));
    let word = |out: &mut Vec<Entity>, x: f64, y: f64, rot: f64, t: &str, align: [i32; 2]| {
        out.push(on(&p.layer, "YAZI", pegax_edit::text([x, y, 0.0], h, rot, t, align)));
    };
    let mut surface = vec![];
    let mut at = 0.0;
    let stop = |out: &mut Vec<Entity>, d: f64, i: usize, invert: f64| {
        let x = p.at[0] + d;
        line(out, "BACA", &[xy(d, invert), xy(d, ground(i))]);
        line(out, "CETVEL", &[[x, p.at[1], 0.0, 0.0], [x, foot, 0.0, 0.0]]);
        word(out, x, foot + (ground(i) - base) * p.vertical + h, 0.0, &s.base.names[i], [1, 1]);
        for (row, t) in [format!("{:.2}", ground(i)), format!("{invert:.2}"), format!("{:.2}", ground(i) - invert), format!("{d:.2}")]
            .iter()
            .enumerate()
        {
            word(out, x - 0.3 * h, foot - ROW * (row as f64 + 0.5), 90.0, t, [1, 1]);
        }
    };
    for (n, &k) in way.iter().enumerate() {
        let (q, r) = (&s.pipes[k], &s.reaches[k]);
        if n == 0 {
            stop(&mut out, 0.0, q.from, q.up);
            surface.push(xy(0.0, ground(q.from)));
        }
        let mut g: Vec<[f64; 2]> = r.ground.iter().map(|[t, z]| [at + r.length * if q.back { 1.0 - t } else { *t }, *z]).collect();
        g.sort_by(|a, b| a[0].total_cmp(&b[0]));
        surface.extend(g.iter().map(|[d, z]| xy(*d, *z)));
        let end = at + r.length;
        for up in [0.0, q.d] {
            line(&mut out, "BORU", &[xy(at, q.up + up), xy(end, q.down + up)]);
        }
        let label = format!("Ø{:.0} J={:.2}‰ L={:.2}", q.d * 1000.0, q.slope * 1000.0, r.length);
        let mid = xy((at + end) / 2.0, (q.up + q.down) / 2.0);
        let turn = to_degrees(atan2((q.down - q.up) * p.vertical, r.length));
        word(&mut out, mid[0], mid[1] - 1.5 * h, turn, &label, [1, 3]);
        at = end;
        surface.push(xy(at, ground(q.to)));
        stop(&mut out, at, q.to, s.invert(q.to).min(q.down));
    }
    line(&mut out, "ZEMIN", &surface);
    for i in 0..=4 {
        let y = foot - ROW * i as f64;
        line(&mut out, "CETVEL", &[[p.at[0] - 25.0, y, 0.0, 0.0], [p.at[0] + at, y, 0.0, 0.0]]);
        if let Some(w) = p.words.get(i) {
            word(&mut out, p.at[0] - 24.0, y - ROW / 2.0, 0.0, w, [0, 2]);
        }
    }
    word(&mut out, p.at[0] - 24.0, foot + h, 0.0, &format!("{base:.2}"), [0, 0]);
    out
}

impl Work {
    pub(crate) fn utility(&self, job: Job) -> Result<Value, TaskError> {
        let terrain = self.current_terrain();
        let mut e = self.editor();
        let mut land = Land { editor: &e, arcs: Arcs::default() };
        let (added, answer) = match job {
            Job::Solve { net: Net::Water, settings, draw, shift } => match press(&land, terrain, &settings.water, shift)? {
                Watered::Bare(b, e) => (vec![], bare(&b, e)),
                Watered::Done(s) => {
                    let mut plan = Plan { layer: draw.as_deref().unwrap_or(""), out: vec![] };
                    if draw.is_some() {
                        water_plan(&s, &mut plan);
                    }
                    (plan.out, water_json(&s, &settings.water))
                }
            },
            Job::Solve { net, settings, draw, shift } => {
                let g = settings.gravity(net)?;
                match gravitate(&mut land, terrain, net, g, shift)? {
                    Gravitated::Bare(b) => (vec![], bare(&b, None)),
                    Gravitated::Done(s) => {
                        let mut plan = Plan { layer: draw.as_deref().unwrap_or(""), out: vec![] };
                        if draw.is_some() {
                            gravity_plan(&s, &mut plan);
                        }
                        (plan.out, gravity_json(&s, g))
                    }
                }
            }
            Job::Profile { net, settings, from, draw, shift } => {
                let g = settings.gravity(net)?;
                let Gravitated::Done(s) = gravitate(&mut land, terrain, net, g, shift)? else {
                    return Err(TaskError::new("util_ground", ""));
                };
                let start = s.base.nearest(from);
                let new = match &draw {
                    Some(p) if !(within(p.vertical, 0.1, 1000.0) && p.at.iter().all(|v| v.is_finite())) => {
                        return Err(TaskError::new("invalid", ""))
                    }
                    Some(p) => draw_profile(&s, start, p),
                    None => vec![],
                };
                (new, profile(&s, start, g))
            }
            Job::Around { net, settings } => {
                let layer = if net == Net::Water { &settings.water.layer } else { &settings.gravity(net)?.layer };
                let l = layout(&land, layer, 0.0, None)?;
                let b = crate::site::view(pegax_calc::raster::box_of(l.nodes.iter()));
                // ince uzun hattın planı da ekranı doldursun
                let short = 0.4 * (b[2] - b[0]).max(b[3] - b[1]);
                let by = [0, 1].map(|k| ((short - (b[k + 2] - b[k])) / 2.0).max(0.0));
                let b = [b[0] - by[0], b[1] - by[1], b[2] + by[0], b[3] + by[1]];
                let contours = terrain.ground().map(|g| crate::site::lines(&crate::site::contours(&crate::site::around(&g, b), None)));
                let crossings = if net == Net::Water { &vec![] } else { &settings.gravity(net)?.crossings };
                let mut lines = vec![];
                for (k, c) in crossings.iter().enumerate().filter(|c| !c.1.layer.trim().is_empty()) {
                    for i in land.ids(&c.layer) {
                        let mut points: Vec<P2> = vec![];
                        for p in prims::of(land.editor.doc(), i as usize) {
                            let Prim::Curve { el, .. } = p else { continue };
                            let q = bounds(&el);
                            if lines.len() >= SHOWN || q[0] > b[2] || q[2] < b[0] || q[1] > b[3] || q[3] < b[1] {
                                continue;
                            }
                            let n = if matches!(el, El::Arc(_)) { 16 } else { 1 };
                            let part: Vec<P2> = (0..=n).map(|j| el.at(j as f64 / n as f64)).collect();
                            if points.last().is_some_and(|p| dist(*p, part[0]) > TOL) {
                                lines.push(json!({ "of": k, "points": std::mem::take(&mut points) }));
                            }
                            points.extend(&part[usize::from(!points.is_empty())..]);
                        }
                        if !points.is_empty() {
                            lines.push(json!({ "of": k, "points": points }));
                        }
                    }
                }
                (vec![], json!({ "view": b, "contours": contours, "crossings": lines }))
            }
            Job::Sheet { net, settings, from, plot, words, path } => {
                let g = settings.gravity(net)?;
                let Gravitated::Done(s) = gravitate(&mut land, terrain, net, g, None)? else {
                    return Err(TaskError::new("util_ground", ""));
                };
                if !plot.valid() {
                    return Err(TaskError::new("invalid", ""));
                }
                let mut w = words.sheet.clone();
                (w.grade, w.design, w.difference, w.station) =
                    (words.pipe.clone(), words.invert.clone(), words.depth.clone(), words.distance.clone());
                let data = sheet(&s, s.base.nearest(from), g);
                let mut pdf = pegax_plot::pdf::Pdf::default();
                pegax_plot::section::profile(&mut pdf, &plot, &w, &data, &|q| w.num(q, 2)).map_err(crate::task::fault)?;
                let count = pdf.pages();
                if let Some(path) = path {
                    let bytes = pdf.finish(&plot.title);
                    pegax_io::replace(&path, |f| std::io::Write::write_all(f, &bytes)).map_err(|e| TaskError::new("save_io", e))?;
                }
                (vec![], json!({ "count": count }))
            }
            Job::Move { net, settings, from, to } => {
                let (layer, names, spacing, nodes, pipes) = match net {
                    Net::Water => (&settings.water.layer, &settings.water.names, 0.0, &settings.water.nodes, &settings.water.pipes),
                    _ => settings.gravity(net).map(|g| (&g.layer, &g.names, g.spacing, &g.nodes, &g.pipes))?,
                };
                if !to.iter().all(|v| v.is_finite()) {
                    return Err(TaskError::new("invalid", ""));
                }
                let base = Base::new(&land, terrain, net, [layer, names], (spacing, None), &[], &[])?;
                let i = base.nearest(from);
                if !base.layout.loose[i] {
                    return Err(TaskError::new("util_held", ""));
                }
                let from = base.layout.nodes[i];
                let moved = Base::new(&land, terrain, net, [layer, names], (spacing, Some([from, to])), nodes, pipes)?;
                let kept = json!({
                    "nodes": moved.node_edits.iter().flatten().collect::<Vec<_>>(), "pipes": moved.pipe_edits.iter().flatten().collect::<Vec<_>>()
                });
                let (mut old, mut new) = (vec![], vec![]);
                for id in land.ids(layer) {
                    let mut x = land.editor.entity(id)?;
                    if pegax_edit::move_vertices(&mut x, from, to, TOL) {
                        old.push(id);
                        new.push(x);
                    }
                }
                if let Some(id) = base.texts[i] {
                    let mut x = land.editor.entity(id)?;
                    if pegax_edit::transform(&mut x, &pegax_geom::Affine::translate(to[0] - from[0], to[1] - from[1])) {
                        old.push(id);
                        new.push(x);
                    }
                }
                e.commit(old, &new)?;
                return Ok(kept);
            }
            Job::Export { net, settings, name, path } => {
                let n = match net {
                    Net::Water => match press(&land, terrain, &settings.water, None)? {
                        Watered::Done(s) => water_network(&s, &name, settings.water.cover),
                        Watered::Bare(_, e) => return Err(e.unwrap_or(TaskError::new("util_ground", ""))),
                    },
                    _ => match gravitate(&mut land, terrain, net, settings.gravity(net)?, None)? {
                        Gravitated::Done(s) => gravity_network(&s, &name),
                        Gravitated::Bare(_) => return Err(TaskError::new("util_ground", "")),
                    },
                };
                (vec![], json!({ "count": export(&path, net.kind(), &n)? }))
            }
        };
        if !added.is_empty() {
            e.commit(vec![], &added)?;
        }
        Ok(answer)
    }
}

/// Kanal kesitlerinin borudaki aralığı ve zeminin eksenden iki yana okunduğu boy, m.
const EVERY: f64 = 20.0;
const ASIDE: f64 = 6.0;

impl Work {
    /// Hendek kesitleri: her borunun başında ve 20 m'de bir, akış yönüne bakılarak. Hendek düşey cidarlıdır.
    pub(crate) fn trenches(&self, net: Net, settings: &Settings) -> Result<Vec<pegax_plot::section::Cross>, TaskError> {
        let g = settings.gravity(net)?;
        let terrain = self.current_terrain();
        let e = self.editor();
        let mut land = Land { editor: &e, arcs: Arcs::default() };
        if g.layer.is_empty() {
            return Ok(vec![]);
        }
        let (Gravitated::Done(s), Some(tin)) = (gravitate(&mut land, terrain, net, g, None)?, terrain.ground()) else {
            return Err(TaskError::new("util_ground", ""));
        };
        let trench = g.trench();
        let mut out = vec![];
        for (k, p) in s.pipes.iter().enumerate() {
            let (el, length) = (&s.base.layout.spans[k].el, s.reaches[k].length);
            let name = format!("{}–{}", s.base.names[p.from], s.base.names[p.to]);
            let outer = p.d * g.outer;
            let half = trench.breadth(p.d) / 2.0;
            for i in 0..=((length - 1e-6) / EVERY) as usize {
                let x = i as f64 * EVERY;
                let place = |x: f64| el.at(if p.back { 1.0 - x / length } else { x / length });
                // doğrultu: borunun o yerindeki teğeti
                let h = 1e-3 * length;
                let (a, b) = (place((x - h).max(0.0)), place((x + h).min(length)));
                let l = pegax_geom::math::hypot(b[0] - a[0], b[1] - a[1]);
                let right = [(b[1] - a[1]) / l, (a[0] - b[0]) / l];
                let at = place(x);
                let aside = |d: f64| [at[0] + right[0] * d, at[1] + right[1] * d];
                let ground: Vec<[f64; 2]> =
                    pegax_tin::analysis::ground_line(&tin, aside(-ASIDE), aside(ASIDE)).into_iter().map(|q| [q[0] - ASIDE, q[1]]).collect();
                let invert = p.up - p.slope * x;
                let bottom = invert - (outer - p.d) / 2.0 - trench.bed;
                let edge = |d: f64| pegax_plot::section::value(&ground, d);
                // zeminin hendek içindeki kırıkları ve iki kenarı
                let mut top: Vec<[f64; 2]> = ground.iter().filter(|q| q[0].abs() < half).copied().collect();
                top.insert(0, [-half, edge(-half)]);
                top.push([half, edge(half)]);
                if top.iter().any(|q| q[1].is_nan() || q[1] <= bottom) {
                    continue;
                }
                let cut: f64 = top.windows(2).map(|w| (w[1][0] - w[0][0]) * ((w[0][1] + w[1][1]) / 2.0 - bottom)).sum();
                let bore = std::f64::consts::PI * outer * outer / 4.0;
                let sand = 2.0 * half * (trench.bed + outer + trench.sand);
                out.push(pegax_plot::section::Cross {
                    name: name.clone(),
                    ground: ground.clone(),
                    design: vec![[-half, edge(-half)], [-half, bottom], [half, bottom], [half, edge(half)]],
                    areas: [cut, (cut - sand).max(0.0), 0.0],
                    stations: vec![x],
                    pipe: Some([invert, p.d, outer]),
                    extra: vec![
                        ("CAP", p.d * 1000.0),
                        ("AKAR_KOTU", invert),
                        ("HENDEK_DERINLIGI", edge(0.0) - bottom),
                        ("HENDEK_GENISLIGI", 2.0 * half),
                        ("KUM_ALANI", (sand.min(cut) - bore).max(0.0)),
                    ],
                    ..Default::default()
                });
            }
        }
        Ok(out)
    }
}

/// Üç boyutlu görünümdeki boru çapı en az bu kadardır, m: ince boru uzaktan da seçilsin.
const SEEN: f64 = 0.1;
/// Bacanın dış yarıçapı, m.
const SHAFT: f64 = 0.6;

/// Çözülebilen şebekelerin boruları ve bacaları. Kotlar akar kotudur; borunun ekseni yarıçap kadar yukarıdadır.
pub(crate) fn solids(land: &mut Land, terrain: &Terrain, settings: &Settings) -> Vec<Mesh> {
    let mut out = vec![];
    let mut shafts = Mesh::new(Part::Manhole);
    let line = |el: &El, up: f64, down: f64| {
        let n = if let El::Arc(a) = el { ((a.sweep.abs() / 0.1).ceil() as usize).max(2) } else { 1 };
        let at = |i: usize| {
            let (t, p) = (i as f64 / n as f64, el.at(i as f64 / n as f64));
            [p[0], p[1], up + (down - up) * t]
        };
        (0..=n).map(at).collect::<Vec<_>>()
    };
    for (net, g, part) in [(Net::Sewer, &settings.sewer, Part::Sewer), (Net::Storm, &settings.storm, Part::Storm)] {
        if g.layer.is_empty() {
            continue;
        }
        let Ok(Gravitated::Done(s)) = gravitate(land, terrain, net, g, None) else { continue };
        let mut m = Mesh::new(part);
        for (k, p) in s.pipes.iter().enumerate() {
            let [a, b] = if p.back { [p.down, p.up] } else { [p.up, p.down] }.map(|z| z + p.d / 2.0);
            m.tube(&line(&s.base.layout.spans[k].el, a, b), (p.d / 2.0).max(SEEN), 12);
        }
        for ((p, n), z) in s.base.layout.nodes.iter().zip(&s.nodes).zip(s.inverts()) {
            if z < n.ground {
                shafts.tube(&[[p[0], p[1], z], [p[0], p[1], n.ground]], SHAFT, 16);
            }
        }
        out.push(m);
    }
    if !settings.water.layer.is_empty() {
        if let Ok(Watered::Done(s)) = press(land, terrain, &settings.water, None) {
            let mut m = Mesh::new(Part::Water);
            for (p, span) in s.pipes.iter().zip(&s.base.layout.spans) {
                let Link::Pipe { d, .. } = p.link else { continue };
                // boru üstü örtü kadar derindedir
                let [a, b] = [span.a, span.b].map(|i| s.base.ground[i].unwrap_or(f64::NAN) - settings.water.cover - d / 2.0);
                m.tube(&line(&span.el, a, b), (d / 2.0).max(SEEN), 12);
            }
            out.push(m);
        }
    }
    out.push(shafts);
    out.retain(|m| !m.index.is_empty());
    out
}

fn gravity_plan(s: &Solved, plan: &mut Plan) {
    for (k, p) in s.pipes.iter().enumerate() {
        let r = &s.reaches[k];
        let label = format!("Ø{:.0} J={:.2}‰ L={:.2}", p.d * 1000.0, p.slope * 1000.0, r.length);
        plan.pipe(s.base.layout.spans[k].el, p.back, [p.up, p.down], &label);
    }
    let inverts = s.inverts();
    for (i, n) in s.nodes.iter().enumerate() {
        plan.node(s.base.layout.nodes[i], &[s.base.names[i].clone(), format!("Z={:.2}", n.ground), format!("A={:.2}", inverts[i])]);
    }
}
fn water_plan(s: &Pressed, plan: &mut Plan) {
    let ground = |i: usize| s.base.ground[i].unwrap_or(0.0);
    for (k, p) in s.pipes.iter().enumerate() {
        let span = &s.base.layout.spans[k];
        let from = if s.state.q[k] >= -STILL { p.a } else { p.b };
        let label = match p.link {
            Link::Pipe { d, .. } => format!("Ø{:.0} L={:.2} Q={:.2}", d * 1000.0, span.length, s.state.q[k].abs() * 1000.0),
            Link::Pump { .. } => format!("P Q={:.2}", s.state.q[k].abs() * 1000.0),
        };
        plan.pipe(span.el, from != span.a, [0.0; 2], &label);
    }
    for i in 0..s.nodes.len() {
        plan.node(
            s.base.layout.nodes[i],
            &[s.base.names[i].clone(), format!("Z={:.2}", ground(i)), format!("P={:.1}", s.state.head[i] - ground(i))],
        );
    }
}

/// Yay boru: LandXML yalnız ara noktasını taşır.
fn through(el: &El) -> Option<[f64; 3]> {
    let p = el.at(0.5);
    matches!(el, El::Arc(_)).then_some([p[0], p[1], f64::NAN])
}
fn network(base: &Base, name: &str, pipes: Vec<pegax_landxml::Pipe>, inverts: Vec<Vec<(String, f64)>>) -> Network {
    let structures = inverts.into_iter().enumerate().map(|(i, v)| {
        let p = base.layout.nodes[i];
        let sump = v.iter().map(|v| v.1).fold(f64::INFINITY, f64::min);
        Structure {
            name: base.names[i].clone(),
            p: Some([p[0], p[1], base.ground[i].unwrap_or(f64::NAN)]),
            sump: Some(sump).filter(|z| z.is_finite()),
            inverts: v,
        }
    });
    Network { name: name.to_owned(), structures: structures.collect(), pipes }
}
fn gravity_network(s: &Solved, name: &str) -> Network {
    let mut inverts = vec![vec![]; s.nodes.len()];
    let (mut pipes, mut used) = (vec![], HashSet::new());
    for (k, p) in s.pipes.iter().enumerate() {
        let n = format!("{}-{}", s.base.names[p.from], s.base.names[p.to]);
        let n = if used.insert([p.from, p.to]) { n } else { format!("{n}#{k}") };
        inverts[p.from].push((n.clone(), p.up));
        inverts[p.to].push((n.clone(), p.down));
        let ends = [p.from, p.to].map(|i| s.base.names[i].clone());
        pipes.push(pegax_landxml::Pipe { name: n, ends, size: Size::Circle(p.d), through: through(&s.base.layout.spans[k].el) });
    }
    network(&s.base, name, pipes, inverts)
}
fn water_network(s: &Pressed, name: &str, cover: f64) -> Network {
    let mut inverts = vec![vec![]; s.nodes.len()];
    let (mut pipes, mut used) = (vec![], HashSet::new());
    for (k, p) in s.pipes.iter().enumerate() {
        let Link::Pipe { d, .. } = p.link else { continue };
        let n = format!("{}-{}", s.base.names[p.a], s.base.names[p.b]);
        let n = if used.insert([p.a, p.b]) { n } else { format!("{n}#{k}") };
        for i in [p.a, p.b] {
            inverts[i].push((n.clone(), s.base.ground[i].unwrap_or(f64::NAN) - cover - d));
        }
        let ends = [p.a, p.b].map(|i| s.base.names[i].clone());
        pipes.push(pegax_landxml::Pipe { name: n, ends, size: Size::Circle(d), through: through(&s.base.layout.spans[k].el) });
    }
    network(&s.base, name, pipes, inverts)
}
fn export(path: &Path, kind: &str, n: &Network) -> Result<usize, TaskError> {
    if !pegax_landxml::is_path(path) {
        return Err(TaskError::new("save_io", path.display()));
    }
    let [date, time] = pegax_landxml::write::now();
    pegax_io::replace(path, |out| pegax_landxml::write::write_networks(out, [&date, &time], &[(kind, n)]))
        .map_err(|e| TaskError::new("save_io", e))
}
