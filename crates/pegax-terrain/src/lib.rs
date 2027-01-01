//! Açık çizimin arazi çalışması: yüzey, eşyükselti, kalite, kazı/dolgu.
//!
//! Ayarlar ve sonuçlar bağımlılık grafında ([`pegax_graph`]) yaşar; bir ayar değişince yalnız ona bağlı sonuçlar yeniden
//! hesaplanır (ör. referans kot değişince hacim; yüzey ve eğriler değil).
//!
//! ```text
//! çizim, zemin kaynağı ──► ham yüzey ──► zemin ─┬─► kalite ─────────┐
//!                          düzeltmeler ──►      ├─► eşyükselti ─────┼─► bindirme (ekran)
//!                               aralık ─────────┘        üçgenler ──┘
//! yol ayarları, zemin ──► tasarım ─┬─► kübaj, kurallar
//!                 istasyon ───────┴─► yolun en kesiti
//! çizim, karşılaştırma ──► ham yüzey ──► ikinci yüzey ──► hacim, boy ve en kesit ◄── zemin, kesit hattı
//! ```
//!
//! Düzeltmeler kaynağa aittir: aynı kaynak zemin de olsa karşılaştırma da olsa düzeltilmiş haliyle kullanılır.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

mod edit;
pub mod road;
pub mod roads;
mod save;
pub mod scene;
pub mod section;
pub mod surfaces;
mod view;

pub use edit::{Edit, Pick, Tool};
pub use save::model as model_document;
pub use section::{CrossArea, Section};
pub use surfaces::{Groups, Input, Members, Named, NamedReport, Objects, Style};
pub use view::{suggested_edge, Band, Compared, Problem as SurfaceProblem, Proposal, Repair};

use edit::Replay;
use pegax_calc::alignment::Problem;
use pegax_calc::earthwork::CrossSection;
use pegax_calc::profile::Pvi;
use pegax_calc::road::{Design as RoadDesign, Road};
use pegax_graph::{Graph, NodeId};
use pegax_model::drawing::TextItem;
use pegax_model::{Document, Drawing, Kind};
use pegax_tin::analysis::{self, Contour, Volume, VolumeCells};
use pegax_tin::repair::Fixed;
use pegax_tin::surface::{self, Quality};
use pegax_tin::{Tin, TinModel};
use road::{RoadReport, Works};
pub use roads::{NamedRoad, RoadLine};
use section::{Chart, Design};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard};

/// Yüzeyin kaynağı. Katman, çizimin katman sırasıdır; `None`: bütün katmanlar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    #[default]
    None,
    /// çizimdeki 3B üçgenler (3DFACE, Netcad üçgeni)
    Triangles { layer: Option<u32> },
    /// kotlu noktalar ve 3B çoklu çizgiler; Delaunay üçgenlemesi
    Points { layer: Option<u32> },
    /// adlı yüzey ([`Settings::surfaces`])
    Named { id: u32 },
}

/// Zeminle karşılaştırılan (proje) yüzeyi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Reference {
    #[default]
    None,
    Level {
        z: f64,
    },
    Surface {
        source: Source,
    },
}

/// Yüzeyin planda boyanışı.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shade {
    #[default]
    None,
    /// eğim sınıfları
    Slope,
    /// eğimin yönü
    Aspect,
    /// kot bantları
    Level,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub ground: Source,
    /// noktadan yüzeyde 3B çoklu çizgiler kırıklık hattı olsun
    pub breaklines: bool,
    /// noktadan yüzeyde dıştaki daha uzun kenarlı üçgenler budanır; 0: budama yok
    pub max_edge: f64,
    /// eşyükselti aralığı; yoksa önerilen
    pub interval: Option<f64>,
    pub reference: Reference,
    /// kazı ve dolgunun sınırı: kapalı çokgen; boşsa iki yüzeyin ortak alanının bütünü
    pub boundary: Vec<[f64; 2]>,
    pub show_triangles: bool,
    pub shade: Shade,
    /// eğrilerin görünüşü; aralık, üçgen ve boyama yukarıdakilerdir
    #[serde(skip_serializing_if = "surfaces::is_default")]
    pub style: Style,
    /// projenin adlı yüzeyleri
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<Named>,
    pub quality: bool,
    /// yapılış sırasıyla düzeltmeler
    pub edits: Vec<SourceEdit>,
    pub section: Section,
    /// yol; some noktası yoksa hesaplanmaz
    /// üzerinde çalışılan yol
    pub road: Option<Road>,
    /// çalışılan yolun kimliği ve adı; ad boşsa arayüz verir
    pub road_id: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub road_name: String,
    /// projedeki öteki yollar
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub roads: Vec<NamedRoad>,
}

impl Settings {
    /// Ayarlarda adı geçen bütün yüzey kaynakları.
    pub fn sources_mut(&mut self) -> impl Iterator<Item = &mut Source> {
        let reference = if let Reference::Surface { source } = &mut self.reference { Some(source) } else { None };
        std::iter::once(&mut self.ground).chain(reference).chain(self.edits.iter_mut().map(|e| &mut e.source))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceEdit {
    pub source: Source,
    #[serde(flatten)]
    pub edit: Edit,
}

/// Seçilebilir kaynak.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    pub source: Source,
    /// katman adı; bütün katmanlarda boş
    pub layer: String,
    /// üçgen ya da nokta sayısı
    pub count: usize,
    /// kırıklık hattı olabilecek 3B çoklu çizgi sayısı
    pub lines: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceInfo {
    pub triangles: usize,
    pub vertices: usize,
    /// plan alanı, m²
    pub area: f64,
    pub z_min: f64,
    pub z_max: f64,
    /// eğim sınıflarının (%0–5, 5–15, 15–30, 30+) plan alanı
    pub slope_areas: [f64; 4],
    /// yönlerin plan alanı: düz, sonra kuzeyden saat yönünde sekiz yön
    pub aspect_areas: [f64; 9],
    /// eğim sınıflarının ve yönlerin plandaki renkleri (`0xRRGGBB`)
    pub slope_colors: [u32; 4],
    pub aspect_colors: [u32; 9],
    /// aynı yerde farklı kotlu, ayıklanan nokta
    pub duplicates: usize,
    /// başka hatla kesiştiği için eklenemeyen kırıklık hattı parçası
    pub failed_breaklines: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeInfo {
    pub cut: f64,
    pub fill: f64,
    pub cut_area: f64,
    pub fill_area: f64,
    pub area: f64,
    pub cell: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QualityInfo {
    pub long_edge: usize,
    pub thin: usize,
    pub spikes: usize,
    pub steep: usize,
    pub flat: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// kaynak seçili ama yüzey kurulamadıysa `None`
    pub surface: Option<SurfaceInfo>,
    pub quality: Option<QualityInfo>,
    pub volume: Option<VolumeInfo>,
    pub contours: usize,
    /// kullanılan aralık
    pub interval: f64,
    /// eğriler sınırı aştı: aralık çok küçük
    pub too_many_contours: bool,
    /// ekrandaki bindirme eskidi; [`Terrain::overlay`] yeniden alınmalı
    pub overlay_changed: bool,
    /// uygulanamayan düzeltmelerin [`Settings::edits`] içindeki sıraları (yalnız zeminin kaynağı)
    pub skipped_edits: Vec<usize>,
    /// kesitler eskidi; [`Terrain::sections`] yeniden alınmalı
    pub sections_changed: bool,
    /// en kesit alanı; karşılaştırma ya da ortak kısım yoksa `None`
    pub cross_area: Option<CrossArea>,
    pub road: Option<RoadReport>,
    /// çalışılan dahil bütün yollar, kimlik sırasıyla
    pub roads: Vec<RoadLine>,
    /// yol eskidi; [`Terrain::road`] yeniden alınmalı
    pub road_changed: bool,
    pub surfaces: Vec<NamedReport>,
    /// kot boyamasının bantları
    pub bands: Vec<Band>,
}

/// İmlecin altındaki yüzey.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Spot {
    pub z: f64,
    /// %; dikey üçgende `None`
    pub slope: Option<f64>,
    /// yüzeyin aşağı baktığı yön: kuzeyden saat yönünde grad; yatay ya da dikeyde `None`
    pub aspect: Option<f64>,
}

/// Çizimin arazi verisi.
#[derive(Default)]
struct Base {
    origin: [f64; 2],
    layers: Vec<String>,
    /// [`Document::separate_surfaces`]
    separate: bool,
    tin: Option<TinModel>,
    points: Vec<([f64; 3], u32)>,
    /// 3B çoklu çizgiler; noktadaki gibi 0 = kot yok, kotsuz köşesi olan çizgi alınmaz
    lines: Vec<(Vec<[f64; 3]>, u32)>,
    /// kotu olan 2B çoklu çizgiler
    flats: Vec<(Vec<[f64; 3]>, u32)>,
}

impl Base {
    fn new(doc: &Document, d: &mut Drawing) -> Base {
        let points = d.points.xy.iter().zip(&d.points.z).zip(&d.points.layer).filter(|p| !p.0 .1.is_nan());
        let index: HashMap<&str, u32> = d.layers.iter().enumerate().map(|(i, l)| (&l.name[..], i as u32)).collect();
        let (mut lines, mut flats) = (vec![], vec![]);
        for e in doc.entities.iter().filter(|e| e.kind() == Kind::LwPolyline && !e.is_paper() && !e.is_hidden()) {
            let (f, closed) = (e.f(), e.ints().first().is_some_and(|f| f & 1 != 0));
            if let (true, Some(l)) = (f[0] != 0.0 && f[0].is_finite(), doc.name(e.layer()).and_then(|n| index.get(n))) {
                let mut v: Vec<[f64; 3]> = f[1..].chunks_exact(3).map(|p| [p[0], p[1], f[0]]).collect();
                if closed && !v.is_empty() {
                    v.push(v[0]);
                }
                flats.push((v, *l));
            }
        }
        for e in doc.entities.iter().filter(|e| e.kind() == Kind::Polyline && !e.is_paper() && !e.is_hidden()) {
            const CLOSED: i32 = 1;
            const MESH: i32 = 16 | 64;
            let flags = e.ints()[0];
            let mut v: Vec<[f64; 3]> = e.f().chunks_exact(4).map(|v| [v[0], v[1], v[2]]).collect();
            let spatial = flags & 8 != 0 && flags & MESH == 0 && v.iter().all(|p| p[2] != 0.0);
            if let (true, Some(l)) = (spatial, doc.name(e.layer()).and_then(|n| index.get(n))) {
                if flags & CLOSED != 0 {
                    v.push(v[0]);
                }
                lines.push((v, *l));
            }
        }
        Base {
            separate: doc.separate_surfaces,
            origin: d.origin,
            layers: d.layers.iter().map(|l| l.name.clone()).collect(),
            // çizim kotu f32'de tutulur; en kısa ondalık karşılığı ölçülen mm'li değeri geri verir
            points: points.map(|((p, z), l)| ([p[0], p[1], z.to_string().parse().unwrap_or(*z as f64)], *l)).collect(),
            lines,
            flats,
            tin: d.tin.take(),
        }
    }

    fn choices(&self) -> Vec<Choice> {
        let mut out = vec![];
        let mut add = |make: fn(Option<u32>) -> Source, by_layer: BTreeMap<u32, [usize; 2]>, min: usize| {
            let total = by_layer.values().fold([0, 0], |s, n| [s[0] + n[0], s[1] + n[1]]);
            let all = (by_layer.len() > 1).then_some((None, total));
            for (layer, n) in all.into_iter().chain(by_layer.iter().map(|(l, n)| (Some(*l), *n))).filter(|c| c.1[0] >= min) {
                let name = layer.map_or(String::new(), |l| self.layers[l as usize].clone());
                out.push(Choice { source: make(layer), layer: name, count: n[0], lines: n[1] });
            }
        };
        let mut n: BTreeMap<u32, [usize; 2]> = BTreeMap::new();
        self.tin.iter().flat_map(|t| &t.tri_layer).for_each(|l| n.entry(*l).or_default()[0] += 1);
        add(|layer| Source::Triangles { layer }, n, 1);
        let mut n: BTreeMap<u32, [usize; 2]> = BTreeMap::new();
        self.points.iter().for_each(|p| n.entry(p.1).or_default()[0] += 1);
        for (v, l) in &self.lines {
            let n = n.entry(*l).or_default();
            *n = [n[0] + v.len(), n[1] + 1];
        }
        add(|layer| Source::Points { layer }, n, 3);
        if self.separate {
            // ilk seçenek varsayılan zemindir: ayrı yüzeylerin toplamı değil en büyüğü
            let n = out.iter().take_while(|c| matches!(c.source, Source::Triangles { .. })).count();
            out[..n].sort_by_key(|c| (c.layer.is_empty(), Reverse(c.count)));
        }
        out
    }

    fn surface(&self, spec: &Spec) -> Option<Ground> {
        match spec.source {
            Source::None | Source::Named { .. } => None,
            Source::Triangles { layer } => {
                let t = self.tin.as_ref()?;
                let m = if layer.is_none() { t.clone() } else { analysis::subset(t, |l| Some(l) == layer)? };
                Some(Ground { tin: Arc::new(Tin::new(m)), duplicates: 0, failed_breaklines: 0, skipped: vec![], fixed: Default::default() })
            }
            Source::Points { layer } => {
                let of = |l: &u32| layer.is_none_or(|k| k == *l);
                let mut p: Vec<[f64; 3]> = self.points.iter().filter(|p| of(&p.1)).map(|p| p.0).collect();
                let mut breaks = vec![];
                for (v, _) in self.lines.iter().filter(|l| of(&l.1)) {
                    if spec.breaklines {
                        breaks.extend((1..v.len()).map(|i| [p.len() + i - 1, p.len() + i]));
                    }
                    p.extend(v);
                }
                let p = by_place(p, &mut breaks);
                let fixed = Arc::new(Fixed::new(breaks.iter().map(|e| e.map(|i| [p[i][0], p[i][1]]))));
                let b = surface::build(&p, &breaks, None, spec.max_edge, "");
                let tin = Arc::new(Tin::new(b.surface?.ordered().to_tin()?));
                Some(Ground { tin, duplicates: b.duplicates, failed_breaklines: b.failed_breaklines, skipped: vec![], fixed })
            }
        }
    }
}

/// Noktalar belgedeki sırayla değil yerleriyle (mm) sıralanır: düzenlenen nesne belgenin sonuna gider, yoksa bir nokta oynayınca
/// uzaktaki üçgenlerin de sırası değişirdi. Aynı yerdeki noktaların belgedeki sırası kalır (ilkinin kotu alınır).
fn by_place(p: Vec<[f64; 3]>, breaks: &mut [[usize; 2]]) -> Vec<[f64; 3]> {
    let key = |q: &[f64; 3]| [0, 1].map(|k| pegax_tin::java_round(q[k] * 1000.0));
    let mut order: Vec<(i64, i64, u32)> = p.iter().map(key).enumerate().map(|(i, [x, y])| (x, y, i as u32)).collect();
    order.sort_unstable();
    if !breaks.is_empty() {
        let mut to = vec![0; p.len()];
        order.iter().enumerate().for_each(|(k, o)| to[o.2 as usize] = k);
        breaks.iter_mut().flatten().for_each(|i| *i = to[*i]);
    }
    order.iter().map(|o| p[o.2 as usize]).collect()
}

/// Yüzeyi belirleyen ayarlar; üçgen kaynağını etkilemeyenler sıfırlanır ki değişince yüzey yeniden kurulmasın.
#[derive(Clone, Debug, PartialEq)]
struct Spec {
    source: Source,
    breaklines: bool,
    max_edge: f64,
}

impl Spec {
    fn new(source: Source, s: &Settings) -> Spec {
        let points = matches!(source, Source::Points { .. });
        Spec { source, breaklines: s.breaklines && points, max_edge: if points && s.max_edge > 0.0 { s.max_edge } else { 0.0 } }
    }
}

struct Ground {
    tin: Arc<Tin>,
    duplicates: usize,
    failed_breaklines: usize,
    /// uygulanamayan düzeltmeler (kaynağın düzeltmeleri içindeki sıra)
    skipped: Vec<usize>,
    /// kırık hatlar
    fixed: Arc<Fixed>,
}

struct Contours {
    interval: f64,
    lines: Vec<Contour>,
    /// yarım eğriler
    half: Vec<Contour>,
    labels: Vec<TextItem>,
    too_many: bool,
}

/// Graf değeri. Büyük sonuçlar paylaşılır ve kimlikleriyle karşılaştırılır.
enum Value {
    Base(Arc<Base>),
    Spec(Spec),
    Style(Style),
    Level(Option<f64>),
    Flag(bool),
    Hide(Vec<Vec<[f64; 2]>>),
    Named(Named),
    Groups(Arc<surfaces::Gathered>),
    Ground(Option<Arc<Ground>>),
    Info(Option<SurfaceInfo>),
    Quality(Option<Arc<Quality>>),
    Contours(Option<Arc<Contours>>),
    Volume(Option<Volume>),
    Overlay(Option<Arc<Drawing>>),
    Edits(Vec<Edit>),
    Section(Section),
    Chart(Option<Arc<Chart>>),
    Area(Option<CrossArea>),
    /// istasyonsuz ayarlar
    Road(Option<Box<Road>>),
    Design(Option<Arc<Result<RoadDesign, Vec<Problem>>>>),
    Works(Option<Arc<Works>>),
    Cross(Option<Arc<CrossSection>>),
}

impl PartialEq for Value {
    fn eq(&self, o: &Value) -> bool {
        fn same<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
            match (a, b) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
        }
        use Value::*;
        match (self, o) {
            (Base(a), Base(b)) => Arc::ptr_eq(a, b),
            (Spec(a), Spec(b)) => a == b,
            (Style(a), Style(b)) => a == b,
            (Level(a), Level(b)) => a == b,
            (Flag(a), Flag(b)) => a == b,
            (Hide(a), Hide(b)) => a == b,
            (Named(a), Named(b)) => a == b,
            (Groups(a), Groups(b)) => Arc::ptr_eq(a, b) || a == b,
            (Ground(a), Ground(b)) => same(a, b),
            (Info(a), Info(b)) => a == b,
            (Quality(a), Quality(b)) => same(a, b),
            (Contours(a), Contours(b)) => same(a, b),
            (Volume(a), Volume(b)) => a == b,
            (Overlay(a), Overlay(b)) => same(a, b),
            (Edits(a), Edits(b)) => a == b,
            (Section(a), Section(b)) => a == b,
            (Chart(a), Chart(b)) => same(a, b),
            (Area(a), Area(b)) => a == b,
            (Road(a), Road(b)) => a == b,
            (Design(a), Design(b)) => same(a, b),
            (Works(a), Works(b)) => same(a, b),
            (Cross(a), Cross(b)) => same(a, b),
            _ => false,
        }
    }
}

/// Düğüm işlevlerinde bağımlılığın değeri; tür grafın kuruluşuyla sabittir.
macro_rules! get {
    ($value:expr, $kind:ident) => {
        match $value {
            Value::$kind(v) => v,
            _ => unreachable!("graf düğümü: {}", stringify!($kind)),
        }
    };
}

struct Nodes {
    base: NodeId,
    ground_spec: NodeId,
    groups: NodeId,
    style: NodeId,
    hide: NodeId,
    raw_ground: NodeId,
    raw_reference: NodeId,
    reference_spec: NodeId,
    level: NodeId,
    boundary: NodeId,
    check_quality: NodeId,
    ground_edits: NodeId,
    reference_edits: NodeId,
    path: NodeId,
    cross: NodeId,
    along: NodeId,
    across: NodeId,
    cross_area: NodeId,
    reference: NodeId,
    road: NodeId,
    /// kaldırılmış yüzeyin ve yolun yeri
    no_ground: NodeId,
    no_design: NodeId,
    station: NodeId,
    design: NodeId,
    works: NodeId,
    road_cross: NodeId,
    ground: NodeId,
    info: NodeId,
    quality: NodeId,
    contours: NodeId,
    volume: NodeId,
    overlay: NodeId,
}

/// Adlı yüzeyin düğümleri.
struct Own {
    named: NodeId,
    raw: NodeId,
    edits: NodeId,
    ground: NodeId,
    info: NodeId,
    /// `raw`'ın bağlı olduğu yüzeyler
    needs: Vec<u32>,
    cycle: bool,
}

struct Work {
    own: BTreeMap<u32, Own>,
    /// çalışılmayan yollar
    roads: BTreeMap<u32, roads::Own>,
    /// çalışılan yolun bağlı olduğu yol zinciri kapanıyor
    road_cycle: bool,
    graph: Graph<Value>,
    /// çizimin katman adları
    layers: Vec<String>,
    n: Nodes,
    /// hesaplanan düğümler, adlarıyla
    made: Vec<(&'static str, NodeId)>,
    /// son hacim hesabının hücreleri; yeni hesap yalnız değişen yerdekileri yeniler
    cells: Arc<Mutex<Option<VolumeCells>>>,
}

impl Work {
    fn new(base: Arc<Base>) -> Work {
        let layers = base.layers.clone();
        let mut g = Graph::new();
        let empty = || Value::Spec(Spec { source: Source::None, breaklines: false, max_edge: 0.0 });
        let base = g.input(Value::Base(base));
        let ground_spec = g.input(empty());
        let reference_spec = g.input(empty());
        let groups = g.input(Value::Groups(Arc::default()));
        let style = g.input(Value::Style(Style::default()));
        let hide = g.input(Value::Hide(vec![]));
        let level = g.input(Value::Level(None));
        let check_quality = g.input(Value::Flag(false));

        // üçüncü bağımlılık varsa kaynak o adlı yüzeydir
        let build = |v: &[&Value]| match v.get(2) {
            Some(named) => Value::Ground(get!(named, Ground).clone()),
            None => Value::Ground(get!(v[0], Base).surface(get!(v[1], Spec)).map(Arc::new)),
        };
        let ground_edits = g.input(Value::Edits(vec![]));
        let reference_edits = g.input(Value::Edits(vec![]));
        let raw_ground = g.computed(&[base, ground_spec], build);
        let raw_reference = g.computed(&[base, reference_spec], build);
        let ground = g.computed(&[raw_ground, ground_edits], edited());
        let reference = g.computed(&[raw_reference, reference_edits], edited());

        // boy kesit yalnız hatta, en kesit yere ve genişliğe de bağlıdır
        let path = g.input(Value::Section(Section::default()));
        let cross = g.input(Value::Section(Section::default()));
        let along = g.computed(&[ground, reference, level, path], |v| {
            let c = get!(v[0], Ground).as_ref().and_then(|g| section::along(&g.tin, &get!(v[3], Section).path, &design(v[1], v[2])));
            Value::Chart(c.map(Arc::new))
        });
        let across = g.computed(&[ground, reference, level, cross], |v| {
            let c = get!(v[0], Ground).as_ref().and_then(|g| section::across(&g.tin, get!(v[3], Section), &design(v[1], v[2])));
            Value::Chart(c.map(Arc::new))
        });
        let cross_area = g.computed(&[across], |v| Value::Area(get!(v[0], Chart).as_deref().and_then(section::area)));
        let info = g.computed(&[ground], |v| Value::Info(get!(v[0], Ground).as_deref().map(info)));
        let quality = g.computed(&[ground, check_quality], |v| {
            let t = get!(v[0], Ground).as_ref().filter(|_| *get!(v[1], Flag));
            Value::Quality(t.map(|g| {
                let s = edit::surface_of(&g.tin.m);
                Arc::new(surface::inspect(&s, surface::LONG_FACTOR, surface::MIN_ANGLE_DEG))
            }))
        });
        // gizlenen yerler çizilmez, hesaba girer
        let shown =
            g.computed(&[ground, hide], |v| Value::Ground(get!(v[0], Ground).as_ref().and_then(|g| view::shown(g, get!(v[1], Hide)))));
        let contours = g.computed(&[shown, style], |v| {
            Value::Contours(get!(v[0], Ground).as_deref().map(|g| Arc::new(view::contours(&g.tin, get!(v[1], Style)))))
        });
        let boundary = g.input(Value::Section(Section::default()));
        let cells = Arc::new(Mutex::new(None));
        let kept = cells.clone();
        let volume = g.computed(&[ground, reference, level, boundary], move |v| {
            let mut kept = lock(&kept);
            let old = kept.take();
            let Some(g) = get!(v[0], Ground) else { return Value::Volume(None) };
            let max = analysis::MAX_CELLS;
            let area = Some(&get!(v[3], Section).path[..]).filter(|p| p.len() > 2);
            let against = match (get!(v[1], Ground), get!(v[2], Level)) {
                (Some(r), _) => analysis::Against::Surface(r.tin.clone()),
                (None, Some(z)) => analysis::Against::Level(*z),
                _ => return Value::Volume(None),
            };
            *kept = VolumeCells::new(old, &g.tin, against, area, max);
            Value::Volume(Some(kept.as_ref().map_or_else(Volume::default, |c| c.volume)))
        });
        let overlay = g.computed(&[base, ground, contours, quality, style, shown], |v| {
            let (Some(g), Some(c)) = (get!(v[1], Ground), get!(v[2], Contours)) else { return Value::Overlay(None) };
            let q = get!(v[3], Quality).as_deref();
            let shown = get!(v[5], Ground).as_deref().map(|s| &*s.tin);
            Value::Overlay(Some(Arc::new(view::overlay(get!(v[0], Base).origin, &g.tin, shown, c, q, get!(v[4], Style)))))
        });
        let road = g.input(Value::Road(None));
        let station = g.input(Value::Level(None));
        let [no_ground, no_design] = [Value::Ground(None), Value::Design(None)].map(|v| g.input(v));
        let design = g.computed(&[ground, road], roads::design);
        let works = g.computed(&[ground, design], roads::works);
        let road_cross = g.computed(&[ground, design, station], |v| {
            let (Some(g), Some(Ok(d)), Some(s)) = (get!(v[0], Ground), get!(v[1], Design).as_deref(), get!(v[2], Level)) else {
                return Value::Cross(None);
            };
            Value::Cross(Some(Arc::new(pegax_calc::earthwork::cross_section(d, &g.tin, s.clamp(0.0, d.alignment.length)))))
        });
        let mut made = vec![];
        for (id, name) in [
            (ground, "zemin"),
            (reference, "karşılaştırma"),
            (raw_ground, "ham zemin"),
            (raw_reference, "ham karşılaştırma"),
            (along, "boy kesit"),
            (across, "en kesit"),
            (cross_area, "kesit alanı"),
            (info, "yüzey özeti"),
            (quality, "kalite"),
            (contours, "eşyükselti"),
            (volume, "hacim"),
            (overlay, "ekran"),
            (design, "yol"),
            (works, "yol kübajı"),
            (road_cross, "yol en kesiti"),
        ] {
            g.name(id, name);
            made.push((name, id));
        }
        let n = Nodes {
            base,
            ground_spec,
            groups,
            style,
            hide,
            raw_ground,
            raw_reference,
            reference_spec,
            level,
            boundary,
            check_quality,
            ground_edits,
            reference_edits,
            path,
            cross,
            along,
            across,
            cross_area,
            reference,
            road,
            no_ground,
            no_design,
            station,
            design,
            works,
            road_cross,
            ground,
            info,
            quality,
            contours,
            volume,
            overlay,
        };
        Work { graph: g, layers, n, made, cells, own: BTreeMap::new(), roads: BTreeMap::new(), road_cycle: false }
    }

    /// Adlı yüzeylerin düğümlerini ayarlara uydurur: yenileri kurar, kalkanları boşaltır, bağları kurar.
    fn settle(&mut self, s: &Settings, used: [Source; 2]) {
        const INPUT: &str = "girdi düğümü";
        let g = &mut self.graph;
        for n in &s.surfaces {
            if self.own.contains_key(&n.id) {
                continue;
            }
            let named = g.input(Value::Named(Named::default()));
            let raw = g.computed(&[self.n.base, self.n.groups, named], |v| {
                let others: Vec<Option<&Tin>> = v[3..].iter().map(|o| get!(o, Ground).as_deref().map(|g| &*g.tin)).collect();
                Value::Ground(get!(v[2], Named).build(get!(v[0], Base), get!(v[1], Groups), &others).map(Arc::new))
            });
            let edits = g.input(Value::Edits(vec![]));
            let ground = g.computed(&[raw, edits], edited());
            let info = g.computed(&[ground], |v| Value::Info(get!(v[0], Ground).as_deref().map(info)));
            for (id, name) in [(raw, "ham yüzey"), (ground, "adlı yüzey"), (info, "adlı yüzey özeti")] {
                g.name(id, name);
                self.made.push((name, id));
            }
            self.own.insert(n.id, Own { named, raw, edits, ground, info, needs: vec![], cycle: false });
        }
        // bağlar önce boşaltılır: iki yüzeyin sırası değişince ara durumda sahte döngü olmasın
        let wanted: Vec<(u32, Vec<u32>)> = self
            .own
            .keys()
            .map(|id| (*id, s.surface(*id).map_or(vec![], |n| n.needs().filter(|k| s.surface(*k).is_some()).collect())))
            .collect();
        let changed: Vec<&(u32, Vec<u32>)> = wanted.iter().filter(|(id, w)| self.own[id].needs != *w || self.own[id].cycle).collect();
        for (id, _) in &changed {
            let o = &self.own[id];
            g.rewire(o.raw, &[self.n.base, self.n.groups, o.named]).expect("bağsız düğüm");
        }
        for (id, w) in changed {
            let mut deps = vec![self.n.base, self.n.groups, self.own[id].named];
            deps.extend(w.iter().map(|k| self.own[k].ground));
            let ok = g.rewire(self.own[id].raw, &deps).is_ok();
            let o = self.own.get_mut(id).expect("adlı yüzey");
            (o.cycle, o.needs) = (!ok, w.clone());
        }
        for (id, o) in &self.own {
            // döngüdeki yüzey kaynaksız kalır; silinenin sonucu boşalır
            let n = s.surface(*id).map_or(Named::default(), Named::shape);
            g.set(o.named, Value::Named(Named { inputs: if o.cycle { vec![] } else { n.inputs }, ..n })).expect(INPUT);
            let list = s.edits.iter().filter(|e| e.source == Source::Named { id: *id }).map(|e| e.edit.clone()).collect();
            g.set(o.edits, Value::Edits(list)).expect(INPUT);
        }
        for (raw, spec, source) in
            [(self.n.raw_ground, self.n.ground_spec, used[0]), (self.n.raw_reference, self.n.reference_spec, used[1])]
        {
            let own = if let Source::Named { id } = source { self.own.get(&id).map(|o| o.ground) } else { None };
            let deps: Vec<NodeId> = [self.n.base, spec].into_iter().chain(own).collect();
            if g.deps(raw) != deps {
                g.rewire(raw, &deps).expect("sondaki düğüm");
            }
        }
    }

    /// `go` yanlış olunca bırakır; kalan hesap sıradakine kalır.
    fn update(&mut self, s: &Settings, go: impl Fn() -> bool) -> Option<Report> {
        let (source, level) = match s.reference {
            Reference::None => (Source::None, None),
            Reference::Level { z } => (Source::None, Some(z)),
            Reference::Surface { source } => (source, None),
        };
        self.settle(s, [s.ground, source]);
        self.settle_roads(s);
        let edits = |of: Source| s.edits.iter().enumerate().filter(move |e| e.1.source == of).map(|(i, e)| (i, e.edit.clone()));
        // adlı yüzey düzeltmesini kendi düğümünde almıştır
        let plain = |of: Source| if let Source::Named { .. } = of { vec![] } else { edits(of).map(|e| e.1).collect() };
        let (g, n) = (&mut self.graph, &self.n);
        for (id, v) in [
            (n.ground_spec, Value::Spec(Spec::new(s.ground, s))),
            (n.reference_spec, Value::Spec(Spec::new(source, s))),
            (n.style, Value::Style(s.style_of(s.ground))),
            (
                n.hide,
                Value::Hide(if let Source::Named { id } = s.ground { s.surface(id).map_or(vec![], |n| n.hide.clone()) } else { vec![] }),
            ),
            (n.level, Value::Level(level)),
            (n.check_quality, Value::Flag(s.quality)),
            (n.ground_edits, Value::Edits(plain(s.ground))),
            (n.reference_edits, Value::Edits(plain(source))),
            (n.road, Value::Road(s.road.as_ref().filter(|r| !r.pis.is_empty()).map(|r| Box::new(Road { station: None, ..r.clone() })))),
            (n.station, Value::Level(s.road.as_ref().and_then(|r| Some(r.station? - r.start)).filter(|s| s.is_finite()))),
            (n.boundary, Value::Section(Section { path: s.boundary.clone(), ..Default::default() })),
            (n.path, Value::Section(Section { path: s.section.path.clone(), ..Default::default() })),
            (n.cross, Value::Section(if s.section.station.is_some() { s.section.clone() } else { Section::default() })),
        ] {
            g.set(id, v).expect("girdi düğümü");
        }
        let changed = g.update_while(go)?;
        let g = &self.graph;
        let c = get!(g.get(n.contours), Contours);
        Some(Report {
            surface: get!(g.get(n.info), Info).clone(),
            quality: get!(g.get(n.quality), Quality).as_ref().map(|q| QualityInfo {
                long_edge: q.long_edge.len(),
                thin: q.thin.len(),
                spikes: q.spikes.len(),
                steep: q.steep.len(),
                flat: q.flat.len(),
            }),
            volume: get!(g.get(n.volume), Volume).map(|v| VolumeInfo {
                cut: v.cut,
                fill: v.fill,
                cut_area: v.cut_area,
                fill_area: v.fill_area,
                area: v.area,
                cell: v.cell,
            }),
            contours: c.as_ref().map_or(0, |c| c.lines.len() + c.half.len()),
            interval: c.as_ref().map_or(0.0, |c| c.interval),
            too_many_contours: c.as_ref().is_some_and(|c| c.too_many),
            overlay_changed: changed.contains(&n.overlay),
            skipped_edits: get!(g.get(n.ground), Ground).as_ref().map_or(vec![], |t| {
                let index: Vec<usize> = edits(s.ground).map(|e| e.0).collect();
                t.skipped.iter().map(|i| index[*i]).collect()
            }),
            sections_changed: changed.contains(&n.along) || changed.contains(&n.across),
            cross_area: *get!(g.get(n.cross_area), Area),
            road: get!(g.get(n.design), Design).as_deref().zip(s.road.as_ref()).map(|(d, r)| {
                let cross = get!(g.get(n.road_cross), Cross).as_deref();
                RoadReport::new(r, d, get!(g.get(n.works), Works).as_deref(), cross)
            }),
            roads: self.road_lines(s),
            surfaces: s
                .surfaces
                .iter()
                .filter_map(|n| Some((n.id, self.own.get(&n.id)?)))
                .map(|(id, o)| NamedReport {
                    id,
                    info: get!(g.get(o.info), Info).clone(),
                    cycle: o.cycle,
                    skipped: get!(g.get(o.ground), Ground).as_ref().map_or(vec![], |t| {
                        let index: Vec<usize> = edits(Source::Named { id }).map(|e| e.0).collect();
                        t.skipped.iter().filter_map(|i| index.get(*i).copied()).collect()
                    }),
                })
                .collect(),
            bands: match (&s.style_of(s.ground).shade, get!(g.get(n.ground), Ground)) {
                (Shade::Level, Some(t)) => view::bands(&t.tin),
                _ => vec![],
            },
            road_changed: [n.design, n.works, n.road_cross]
                .iter()
                .chain(self.roads.values().map(|o| &o.works))
                .any(|i| changed.contains(i)),
        })
    }
}

/// Kurulmuş karşılaştırma ([`Terrain::against`]).
pub enum Against {
    Level(f64),
    Surface(Arc<Tin>),
}

/// Kurulmuş yolun sonuçları ([`Terrain::works`]).
pub struct RoadWorks {
    design: Arc<Result<RoadDesign, Vec<Problem>>>,
    pub works: Arc<Works>,
    pub ground: Arc<Tin>,
}
impl RoadWorks {
    pub fn design(&self) -> &RoadDesign {
        self.design.as_ref().as_ref().expect("kurulmuş yol")
    }
}

/// Açık çizimin arazi çalışması. Uzun hesap sürerken [`at`](Self::at) beklemez.
pub struct Terrain {
    choices: Mutex<Vec<Choice>>,
    work: Mutex<Work>,
    ground: Mutex<Option<Arc<Tin>>>,
    /// son hesabın ayarları
    last: Mutex<Settings>,
    /// en son istenen hesabın numarası; süren hesap eskiyse bırakılır
    wanted: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Terrain {
    /// Çizimin üçgen modelini devralır (`d.tin` boşalır). Hiçbir yüzey kurulmaz; ilk [`update`](Self::update) bekler.
    pub fn new(doc: &Document, d: &mut Drawing) -> Terrain {
        let base = Arc::new(Base::new(doc, d));
        Terrain {
            choices: Mutex::new(base.choices()),
            work: Mutex::new(Work::new(base)),
            ground: Mutex::new(None),
            last: Mutex::default(),
            wanted: AtomicU64::new(0),
        }
    }
    /// Çizim düzenlendi: yüzey kaynakları yenilenir. Katman sıraları aynı kalmalıdır; sonuçlar sıradaki [`update`](Self::update)'te.
    pub fn rebase(&self, doc: &Document, d: &mut Drawing) {
        self.interrupt();
        let base = Arc::new(Base::new(doc, d));
        *lock(&self.choices) = base.choices();
        let mut w = lock(&self.work);
        w.layers = base.layers.clone();
        let node = w.n.base;
        w.graph.set(node, Value::Base(base)).expect("girdi düğümü");
    }
    pub fn choices(&self) -> Vec<Choice> {
        lock(&self.choices).clone()
    }
    pub fn update(&self, s: &Settings) -> Report {
        self.solve(s, || true).expect("durdurulmayan hesap")
    }
    /// [`update`](Self::update); bu sırada yenisi istenirse ya da [`interrupt`](Self::interrupt) çağrılırsa bırakır: `None`.
    /// Süren düğüm biter, sıradakine geçilmez.
    pub fn update_latest(&self, s: &Settings) -> Option<Report> {
        let mine = self.wanted.fetch_add(1, SeqCst) + 1;
        self.solve(s, || self.wanted.load(SeqCst) == mine)
    }
    /// Verilen katman ve türde nesneler değişince yeniden hesaplanacak sonuçlar.
    pub fn affected(&self, touched: &[(String, Kind)]) -> Vec<&'static str> {
        let s = lock(&self.last);
        let layers = &lock(&self.work).layers;
        /// Adlı yüzeyin kaynaklarından biri, gerekirse başka yüzeyler üzerinden, değişti mi.
        fn reaches(s: &Settings, n: &Named, on: &dyn Fn(&Source) -> bool, deep: usize) -> bool {
            deep < 50
                && n.inputs.iter().any(|i| match i {
                    Input::Points { layer } | Input::Contours { layer } => on(&Source::Points { layer: *layer }),
                    Input::Triangles { layer } => on(&Source::Triangles { layer: *layer }),
                    Input::Group { .. } => on(&Source::Points { layer: None }),
                    Input::Objects { .. } => on(&Source::Points { layer: None }) || on(&Source::Triangles { layer: None }),
                    Input::Surface { id } => s.surface(*id).is_some_and(|n| reaches(s, n, on, deep + 1)),
                })
        }
        let plain = |source: &Source| {
            let (layer, kinds) = match source {
                Source::None => return false,
                Source::Named { .. } => return false,
                Source::Triangles { layer } => (layer, &[Kind::Face3d, Kind::Solid, Kind::Trace, Kind::Polyline][..]),
                Source::Points { layer } => (layer, &[Kind::Point, Kind::Polyline, Kind::LwPolyline][..]),
            };
            let name = layer.map(|l| layers.get(l as usize));
            touched.iter().any(|(l, k)| kinds.contains(k) && name.is_none_or(|n| n == Some(l)))
        };
        let on = |source: &Source| match source {
            Source::Named { id } => s.surface(*id).is_some_and(|n| reaches(&s, n, &plain, 0)),
            _ => plain(source),
        };
        let ground = on(&s.ground);
        let against = matches!(&s.reference, Reference::Surface { source } if on(source));
        let either = ground || against;
        let list = [
            ("surface", ground),
            ("contours", ground),
            ("volume", either && s.reference != Reference::None),
            ("sections", either && s.section.path.len() > 1),
            ("road", ground && s.road.is_some()),
        ];
        list.into_iter().filter(|l| l.1).map(|l| l.0).collect()
    }
    /// Süren [`update_latest`](Self::update_latest) bırakılır.
    pub fn interrupt(&self) {
        self.wanted.fetch_add(1, SeqCst);
    }
    fn solve(&self, s: &Settings, go: impl Fn() -> bool) -> Option<Report> {
        let mut w = lock(&self.work);
        let r = w.update(s, go)?;
        lock(&self.last).clone_from(s);
        *lock(&self.ground) = get!(w.graph.get(w.n.ground), Ground).as_ref().map(|g| g.tin.clone());
        Some(r)
    }
    /// Hesaplanan düğümler ve her birinin kaç kez hesaplandığı.
    pub fn runs(&self) -> Vec<(&'static str, u32)> {
        let w = lock(&self.work);
        w.made.iter().map(|(name, id)| (*name, w.graph.runs(*id))).collect()
    }
    /// Son hacim hesabında yeniden hesaplanan hücre ve bütün hücre sayısı.
    pub fn volume_cells(&self) -> Option<[usize; 2]> {
        lock(&lock(&self.work).cells).as_ref().map(|c| [c.counted, c.total()])
    }
    /// Ekrana çizilecek eğriler, üçgenler ve sorunlu yerler (`pegax_model::wire` ile gönderilir). Yüzey yoksa boş çizim.
    pub fn overlay(&self) -> Arc<Drawing> {
        let w = lock(&self.work);
        get!(w.graph.get(w.n.overlay), Overlay).clone().unwrap_or_default()
    }
    /// Boy ve en kesit, [`section::encode`] biçiminde.
    pub fn sections(&self) -> Vec<u8> {
        let w = lock(&self.work);
        section::encode([w.n.along, w.n.across].map(|n| get!(w.graph.get(n), Chart).as_deref()))
    }
    /// Yolun planı, boy kesiti, kübaj tablosu ve seçili en kesiti, [`road::encode`] biçiminde.
    pub fn road(&self) -> Vec<u8> {
        let w = lock(&self.work);
        road::encode(get!(w.graph.get(w.n.works), Works).as_deref(), get!(w.graph.get(w.n.road_cross), Cross).as_deref())
    }
    /// Yolun `s` istasyonundaki en kesiti ([`road::encode_cross`]); ayarları değiştirmez. Yol yoksa bütün diziler boş.
    pub fn cross_at(&self, s: f64) -> Vec<u8> {
        let w = self.works();
        let c = w.as_ref().filter(|_| s.is_finite()).map(|w| {
            let d = w.design();
            pegax_calc::earthwork::cross_section(d, &w.ground, (s - w.works.start).clamp(0.0, d.alignment.length))
        });
        road::encode_cross(c.as_ref())
    }
    /// Kurulmuş yol: tasarım, kübaj ve zemin.
    pub fn works(&self) -> Option<RoadWorks> {
        self.works_of(None)
    }
    /// Verilen yolun sonuçları; `None` ya da kendi kimliği: çalışılan.
    pub fn works_of(&self, id: Option<u32>) -> Option<RoadWorks> {
        let own = lock(&self.last).road_id;
        let id = id.filter(|id| *id != own);
        let w = lock(&self.work);
        let (design, works) = match id {
            None => (w.n.design, w.n.works),
            Some(id) => w.roads.get(&id).map(|o| (o.design, o.works))?,
        };
        let design = get!(w.graph.get(design), Design).clone().filter(|d| d.is_ok())?;
        let works = get!(w.graph.get(works), Works).clone()?;
        let ground = get!(w.graph.get(w.n.ground), Ground).as_ref()?.tin.clone();
        Some(RoadWorks { design, works, ground })
    }
    /// Kırmızı çizginin kazı ile dolguyu eşitleyen kot farkı ve noktaları (istasyonları kesintisiz); `pvi` yoksa bütün çizgi oynar.
    pub fn balance_road(&self, pvi: Option<usize>) -> Option<(f64, Vec<Pvi>)> {
        let w = lock(&self.work);
        let road = get!(w.graph.get(w.n.road), Road).clone()?;
        let ground = get!(w.graph.get(w.n.ground), Ground).as_ref()?.tin.clone();
        drop(w);
        pegax_calc::earthwork::balance(&road, &ground, pvi, |a| road::ground(a, &ground))
    }
    /// Üç boyutlu görünüm: zemin, yol, karşılaştırma ve `drawing`'in `visible` katmanları araziye serilmiş. Yüzey yoksa `None`.
    /// Çizimin `skip`'teki nesneleri serilmez. `differ`: zeminin karşılaştırılanla farkı istenir (yol konmaz).
    pub fn scene(&self, drawing: Option<(&Drawing, &[bool], &HashSet<i32>)>, differ: bool) -> Option<scene::Scene> {
        let w = lock(&self.work);
        let ground = get!(w.graph.get(w.n.ground), Ground).clone()?;
        let reference = get!(w.graph.get(w.n.reference), Ground).clone();
        let level = *get!(w.graph.get(w.n.level), Level);
        let boundary = get!(w.graph.get(w.n.boundary), Section).path.clone();
        let design = get!(w.graph.get(w.n.design), Design).clone();
        drop(w);
        let other = match (&reference, level) {
            (Some(r), _) => Some(scene::Other::Surface(&r.tin)),
            (None, Some(z)) => Some(scene::Other::Level(z, &boundary)),
            _ => None,
        };
        Some(scene::scene(&ground.tin, other, design.as_deref().and_then(|d| d.as_ref().ok()), drawing, differ))
    }
    /// Nokta gruplarının üyeleri; [`update`](Self::update) bunları kullanan yüzeyleri yeniler.
    pub fn set_groups(&self, groups: Groups) {
        let mut w = lock(&self.work);
        let node = w.n.groups;
        let objects = get!(w.graph.get(node), Groups).objects.clone();
        w.graph.set(node, Value::Groups(Arc::new(surfaces::Gathered { groups, objects }))).expect("girdi düğümü");
    }
    /// Yüzeyler için tek tek seçilmiş nesneler ([`Input::Objects`]).
    pub fn set_objects(&self, objects: Objects) {
        let mut w = lock(&self.work);
        let node = w.n.groups;
        let groups = get!(w.graph.get(node), Groups).groups.clone();
        w.graph.set(node, Value::Groups(Arc::new(surfaces::Gathered { groups, objects }))).expect("girdi düğümü");
    }
    /// Adlı yüzey, düzeltmeleriyle; `None`: seçili zemin.
    pub fn surface(&self, id: Option<u32>) -> Option<Arc<Tin>> {
        Some(self.grounded(id)?.tin.clone())
    }
    fn grounded(&self, id: Option<u32>) -> Option<Arc<Ground>> {
        let w = lock(&self.work);
        let node = match id {
            Some(id) => w.own.get(&id)?.ground,
            None => w.n.ground,
        };
        get!(w.graph.get(node), Ground).clone()
    }
    /// Zeminin ve karşılaştırılan yüzeyin kaynağı.
    pub fn sources(&self) -> [Source; 2] {
        let w = lock(&self.work);
        [w.n.ground_spec, w.n.reference_spec].map(|n| get!(w.graph.get(n), Spec).source)
    }
    /// Kurulmuş zemin.
    pub fn ground(&self) -> Option<Arc<Tin>> {
        lock(&self.ground).clone()
    }
    /// Kazı ve dolgunun karşılaştırıldığı yüzey ya da kot.
    pub fn against(&self) -> Option<Against> {
        let w = lock(&self.work);
        let surface = get!(w.graph.get(w.n.reference), Ground).as_ref().map(|g| Against::Surface(g.tin.clone()));
        surface.or(get!(w.graph.get(w.n.level), Level).map(Against::Level))
    }
    /// Kesit hattının boy ve en kesiti.
    pub fn charts(&self) -> [Option<Arc<Chart>>; 2] {
        let w = lock(&self.work);
        [w.n.along, w.n.across].map(|n| get!(w.graph.get(n), Chart).clone())
    }
    /// Yolun planı, kaydedilebilir yeni bir belge olarak; yol yoksa `None`.
    pub fn road_document(&self) -> Option<Document> {
        let w = lock(&self.work);
        let design = get!(w.graph.get(w.n.design), Design).clone()?;
        let works = get!(w.graph.get(w.n.works), Works).clone()?;
        Some(save::road(design.as_ref().as_ref().ok()?, &works))
    }
    /// Düzeltme aracının `max` uzaklık içinde bulduğu eleman.
    pub fn pick(&self, tool: Tool, x: f64, y: f64, max: f64) -> Option<Pick> {
        let t = lock(&self.ground).clone()?;
        edit::pick(&t, tool, x, y, max)
    }
    /// Zemin ve eşyükseltiler, kaydedilebilir yeni bir belge olarak; yüzey yoksa `None`.
    pub fn document(&self) -> Option<Document> {
        let w = lock(&self.work);
        let tin = get!(w.graph.get(w.n.ground), Ground).as_ref()?.tin.clone();
        let contours = get!(w.graph.get(w.n.contours), Contours).clone()?;
        let points = matches!(get!(w.graph.get(w.n.ground_spec), Spec).source, Source::Points { .. });
        let layers = if points { &[] } else { &w.layers[..] };
        Some(save::document(&tin.m, layers, &contours))
    }
    /// Çizilen eğriler ve kot yazıları, belge olarak.
    pub fn contour_document(&self) -> Option<Document> {
        let w = lock(&self.work);
        let c = get!(w.graph.get(w.n.contours), Contours).clone()?;
        Some(save::contours(&c, get!(w.graph.get(w.n.style), Style)))
    }
    /// Seçili zeminin kot bantları.
    pub fn level_bands(&self) -> Option<Vec<Band>> {
        let t = self.ground()?;
        Some(view::bands(&t))
    }
    /// Yolun güzergâhını ve kırmızı çizgisini (`road`) ya da zemini LandXML olarak yazar; yazılan eleman sayısını verir.
    pub fn landxml(&self, road: bool, name: &str, out: &mut impl std::io::Write) -> std::io::Result<usize> {
        use pegax_calc::earthwork::{cross_section, stations};
        use pegax_landxml::write::{now, write, Route};
        let [date, time] = now();
        let stamp = [&date[..], &time[..]];
        let missing = || std::io::Error::other("yazılacak yol ya da yüzey yok");
        if road {
            let w = lock(&self.work);
            let design = get!(w.graph.get(w.n.design), Design).clone().ok_or_else(missing)?;
            drop(w);
            let d = design.as_ref().as_ref().map_err(|_| missing())?;
            let ground = lock(&self.ground).clone();
            let mut sections = ground.iter().flat_map(|t| stations(d).into_iter().map(move |s| cross_section(d, t, s)));
            let r = Route {
                name,
                start: d.start,
                equations: &d.equations,
                axis: &d.alignment,
                profile: &d.profile,
                banking: &d.banking(),
                sections: &mut sections,
            };
            return write(out, stamp, &[], &mut [r]);
        }
        let tin = lock(&self.ground).clone().ok_or_else(missing)?;
        write(out, stamp, &[(name, &tin.m)], &mut [])
    }
    /// Zeminin verilen yerlerdeki kotu; dışında `None`.
    pub fn heights(&self, points: &[[f64; 2]]) -> Vec<Option<f64>> {
        let t = lock(&self.ground).clone();
        points.iter().map(|p| t.as_ref().map(|t| t.z_at(p[0], p[1])).filter(|z| !z.is_nan())).collect()
    }
    pub fn at(&self, x: f64, y: f64) -> Option<Spot> {
        let t = lock(&self.ground).clone()?;
        let k = t.triangle_at(x, y)?;
        let [slope, aspect] = t.m.slope_at(k);
        let flat = slope < 1e-9;
        Some(Spot { z: t.z_at(x, y), slope: Some(slope).filter(|s| !s.is_nan()), aspect: Some(aspect).filter(|a| !a.is_nan() && !flat) })
    }
}

/// Ham yüzeye düzeltmeleri uygulayan düğüm işlevi.
fn edited() -> impl Fn(&[&Value]) -> Value + Send {
    let replay = Replay::default();
    move |v| {
        let raw = get!(v[0], Ground);
        let edits = get!(v[1], Edits);
        if edits.is_empty() {
            return Value::Ground(raw.clone());
        }
        Value::Ground(raw.as_ref().and_then(|g| {
            let e = replay.run(&g.tin, &g.fixed, edits)?;
            Some(Arc::new(Ground {
                tin: e.tin,
                duplicates: g.duplicates,
                failed_breaklines: g.failed_breaklines,
                skipped: e.skipped,
                fixed: g.fixed.clone(),
            }))
        }))
    }
}

/// Karşılaştırma: ikinci yüzey ya da sabit kot.
fn design<'a>(reference: &'a Value, level: &Value) -> Design<'a> {
    match (get!(reference, Ground), get!(level, Level)) {
        (Some(r), _) => Design::Surface(&r.tin),
        (None, Some(z)) => Design::Level(*z),
        _ => Design::None,
    }
}

fn info(g: &Ground) -> SurfaceInfo {
    let t = &g.tin;
    let mut aspect_areas = [0.0; 9];
    for k in 0..t.m.triangle_count() {
        aspect_areas[analysis::aspect_class(t.m.slope_at(k))] += t.m.plan_area_of(k);
    }
    SurfaceInfo {
        triangles: t.m.triangle_count(),
        vertices: t.m.x.len(),
        area: t.m.plan_area(),
        z_min: t.min[2],
        z_max: t.max[2],
        slope_areas: analysis::slope_areas(&t.m),
        aspect_areas,
        slope_colors: view::SLOPE_COLORS,
        aspect_colors: view::ASPECT_COLORS,
        duplicates: g.duplicates,
        failed_breaklines: g.failed_breaklines,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// En kesit yeri değişince tasarım ve kübaj yeniden hesaplanmaz.
    #[test]
    fn station_does_not_recompute_the_table() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Ucgen_Model.NCZ");
        let doc = pegax_io::read_file(&path).unwrap();
        let t = Terrain::new(&doc, &mut pegax_model::tessellate(&doc, Default::default()));
        let ground = t.choices().iter().find(|c| matches!(c.source, Source::Triangles { .. })).unwrap().source;
        let mut s = Settings { ground, ..Default::default() };
        t.update(&s);
        let b = t.overlay().bounds;
        let mid = [(b.min[0] + b.max[0]) / 2.0, (b.min[1] + b.max[1]) / 2.0];
        let pi = |d: f64| pegax_calc::alignment::Pi { x: mid[0] + d, y: mid[1], ..Default::default() };
        s.road = Some(Road { pis: vec![pi(-10.0), pi(10.0)], ..Default::default() });
        let works = |t: &Terrain| {
            let w = lock(&t.work);
            get!(w.graph.get(w.n.works), Works).clone().expect("yol yok")
        };
        t.update(&s);
        let first = works(&t);
        s.road.as_mut().unwrap().station = Some(5.0);
        assert!(t.update(&s).road.unwrap().cross.is_some());
        assert!(Arc::ptr_eq(&first, &works(&t)));
    }
}
