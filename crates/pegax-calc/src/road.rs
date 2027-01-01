//! Ayarlardan yol: güzergâh, kırmızı çizgi, dever, genişletme ve tip kesit. Verilmeyen değerler KGM el kitabından önerilir.

use crate::alignment::{Alignment, Curve, Pi, Problem};
use crate::profile::{Profile, Pvi};
use crate::slope::{Limit, SlopeRule, Stratum};
use crate::standard::{self, at, RoadClass, Super, Topo};
use crate::station::{self, Equation, Region};
use serde::{Deserialize, Serialize};

/// Üstyapı tabakası, üstten alta sıralı.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Layer {
    pub name: String,
    /// m
    pub thickness: f64,
    /// bankete de serilir; değilse şeritlerin kenarında biter
    pub shoulder: bool,
    /// üst kenarının şerit ya da platform kenarından taşması, m
    pub extra: f64,
    /// sıkışmış birim hacim ağırlığı, t/m³
    pub density: Option<f64>,
}

/// Genişletme: ek şerit, durak cebi, tırmanma şeridi. Kurp genişletmesine eklenir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LaneChange {
    /// sol ve sağ yana eklenen genişlik, m; eksi: daralma
    pub width: [f64; 2],
    /// bütün genişliğin başı ve sonu; istasyonlar `Road::start`'a göre
    pub s0: f64,
    pub s1: f64,
    /// giriş ve çıkış kaması, m; boşsa hızdan ([`taper`])
    pub taper: [Option<f64>; 2],
}

/// Kaydırılan genişliğe ve hıza (km/sa) göre kama boyu, m: 70 km/sa ve üstünde V·w/1,6, altında V²·w/155 (MUTCD, metrik).
pub fn taper(v: f64, width: f64) -> f64 {
    let w = width.abs();
    if v >= 70.0 {
        v * w / 1.6
    } else {
        v * v * w / 155.0
    }
}
/// En kısa kama: platform sıçramasın.
const MIN_TAPER: f64 = 1.0;

/// Yolun ayarları. Genişlikler eksenin bir yanı için, m; eğimler %; şevler yatay / düşey.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Road {
    pub pis: Vec<Pi>,
    /// yolun başındaki istasyon (km), m; `pvis` ve `station` buna göredir
    pub start: f64,
    /// istasyon eşitlikleri; `pvis` ve `station` eşitlikten etkilenmez (kesintisizdir)
    pub equations: Vec<Equation>,
    /// ikiden azsa zeminin iki ucunu birleştiren tek eğim
    pub pvis: Vec<Pvi>,
    pub class: String,
    pub topo: Topo,
    /// tasarım hızı, km/sa
    pub speed: Option<f64>,
    /// azami dever
    pub emax: Option<f64>,
    /// orta refüjün yarısı
    pub median: Option<f64>,
    pub lanes: Option<f64>,
    pub shoulder: Option<f64>,
    pub crossfall: Option<f64>,
    /// üstyapı kalınlığı: toprak işi platformda kırmızı çizginin bu kadar altındadır
    pub pavement: Option<f64>,
    /// üstyapı tabakaları; `pavement` verilmemişse kalınlıkları toplanır
    pub layers: Vec<Layer>,
    /// tabaka kenarlarının şevi (yatay / düşey)
    pub layer_slope: Option<f64>,
    /// ek şerit ve cepler
    pub lane_changes: Vec<LaneChange>,
    /// kurpta dever ve genişletme
    pub superelevation: bool,
    pub widening: bool,
    pub ditch_depth: Option<f64>,
    pub ditch_width: Option<f64>,
    /// hendeğin yola bakan şevi
    pub ditch_slope: Option<f64>,
    pub cut_slope: Option<f64>,
    pub fill_slope: Option<f64>,
    /// palye: şev bu yükseklikte bir basamak yapar; 0 ya da boşsa palye yok. Kazıda şevin dibinden, dolguda platformdan ölçülür
    pub cut_bench_height: Option<f64>,
    pub cut_bench_width: Option<f64>,
    pub fill_bench_height: Option<f64>,
    pub fill_bench_width: Option<f64>,
    /// palyenin aşağıya (kazıda yola, dolguda dışarı) eğimi, %; eksi: şevin içine
    pub bench_slope: Option<f64>,
    /// şev uçları arasında sıyrılan bitkisel toprağın kalınlığı
    pub topsoil: Option<f64>,
    /// en kesit aralığı
    pub interval: Option<f64>,
    /// 1 m³ dolgu için gereken kazı (yerinde), m³
    pub compaction: Option<f64>,
    /// kurpta alan merkezinin eksenden kaçıklığı hacme katılsın
    pub curve_correction: bool,
    /// gösterilen en kesit
    pub station: Option<f64>,
    /// üst zeminin altındaki tabakalar, yukarıdan aşağı
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub strata: Vec<Stratum>,
    /// şev kuralları; boşsa `cut_slope`, `fill_slope` ve palye ölçüleri iki kural sayılır ([`Road::rules`])
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub slope_rules: Vec<SlopeRule>,
    /// kamulaştırma sınırı; aşan yanda duvar
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub limits: Vec<Limit>,
    pub wall_step: Option<f64>,
    pub wall_most: Option<f64>,
    /// banketin dışındaki parçalar, sol ve sağ
    pub parts: [Vec<Part>; 2],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<TypeRange>,
    /// kırmızı çizginin geçmesi gereken noktalar (istasyon, kot)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fixed: Vec<[f64; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
    /// depo ve ariyet yerleri; kütle eğrisine girer
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub depots: Vec<Depot>,
}

/// Depo (`volume` eksi: yoldan alınır) ya da ariyet (artı: yola gelir), m³.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Depot {
    pub name: String,
    pub s: f64,
    pub volume: f64,
}

/// Banketten sonra dışarı eklenen parça: kaldırım, otopark, bordür, yeşil bant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Part {
    pub kind: String,
    pub width: f64,
    /// dışarı doğru enine eğim, %; eksi dışarı alçalır
    pub slope: f64,
    /// iç kenarındaki bordürün yüksekliği
    pub height: f64,
    /// kendi yapısının kalınlığı (toprak işi bu kadar altındadır)
    pub depth: f64,
}

/// Km aralığına atanan tip kesit; verilmeyen ölçü yolunkidir. Aralığın başında `transition` boyunca öncekinden geçilir.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TypeRange {
    pub name: String,
    pub s0: f64,
    pub s1: f64,
    pub transition: f64,
    pub median: Option<f64>,
    pub lanes: Option<f64>,
    pub shoulder: Option<f64>,
    /// sol ve sağ; `None`: yolunkiler
    pub parts: Option<[Vec<Part>; 2]>,
}

/// Yolun ucunun bir ana yola bağlanması: uç kotu (ve istenirse eğimi) ana yolun kaplamasını izler.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Link {
    /// ana yolun kimliği
    pub road: u32,
    /// yolun sonu; değilse başı
    pub end: bool,
    /// eğimi de sürdürülen boy; 0 yalnız kot
    pub grade: f64,
}

impl Default for Road {
    fn default() -> Road {
        Road {
            pis: vec![],
            start: 0.0,
            equations: vec![],
            pvis: vec![],
            class: "2".into(),
            topo: Topo::Rolling,
            speed: None,
            emax: None,
            median: None,
            lanes: None,
            shoulder: None,
            crossfall: None,
            pavement: None,
            layers: vec![],
            layer_slope: None,
            lane_changes: vec![],
            superelevation: true,
            widening: true,
            ditch_depth: None,
            ditch_width: None,
            ditch_slope: None,
            cut_slope: None,
            fill_slope: None,
            cut_bench_height: None,
            cut_bench_width: None,
            fill_bench_height: None,
            fill_bench_width: None,
            bench_slope: None,
            topsoil: None,
            interval: None,
            compaction: None,
            curve_correction: false,
            station: None,
            strata: vec![],
            slope_rules: vec![],
            limits: vec![],
            wall_step: None,
            wall_most: None,
            parts: Default::default(),
            types: vec![],
            fixed: vec![],
            links: vec![],
            depots: vec![],
        }
    }
}

/// Hesapta kullanılan değerler (arayüzde boş alanın önerisi).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Used {
    pub speed: f64,
    pub emax: f64,
    pub max_grade: f64,
    pub median: f64,
    pub lanes: f64,
    pub shoulder: f64,
    pub crossfall: f64,
    pub pavement: f64,
    pub layer_slope: f64,
    pub ditch_depth: f64,
    pub ditch_width: f64,
    pub ditch_slope: f64,
    pub cut_slope: f64,
    pub fill_slope: f64,
    pub cut_bench_height: f64,
    pub cut_bench_width: f64,
    pub fill_bench_height: f64,
    pub fill_bench_width: f64,
    pub bench_slope: f64,
    pub topsoil: f64,
    pub interval: f64,
    pub compaction: f64,
}

impl Layer {
    /// m; anlamsızsa 0
    pub fn depth(&self) -> f64 {
        Some(self.thickness).filter(|t| t.is_finite() && *t > 0.0).unwrap_or(0.0)
    }
}

/// Dikeye yakın şev sınırı (şartnamedeki `Slope.safeM`).
const STEEPEST: f64 = 0.001;
/// En küçük palye yüksekliği ve genişliği: kesitte sayısız basamak oluşmasın.
const MIN_BENCH: f64 = 0.5;
/// Çizilemeyecek kadar sık kesit istenmesin.
const MIN_INTERVAL: f64 = 0.1;

impl Used {
    pub fn new(r: &Road) -> Used {
        let c = standard::class(&r.class);
        let t = r.topo as usize;
        let or = |v: Option<f64>, d: f64| v.filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(d);
        let pos = |v: Option<f64>, d: f64| v.filter(|v| v.is_finite() && *v > 0.0).unwrap_or(d);
        let step = |v: Option<f64>| Some(or(v, 0.0)).filter(|v| *v > 0.0).map_or(0.0, |v| v.max(MIN_BENCH));
        let lanes = c.lane[t] * if c.divided { 2.0 } else { 1.0 };
        let median = match c.platform[t] {
            _ if !c.divided => 0.0,
            p if p.is_nan() => 1.0,
            p => (p / 2.0 - lanes - c.shoulder[t]).max(0.0),
        };
        Used {
            speed: pos(r.speed, c.speeds[t][1]).clamp(20.0, 120.0),
            emax: pos(r.emax, c.emax).min(12.0),
            max_grade: c.max_grade[t],
            median: or(r.median, median),
            lanes: pos(r.lanes, lanes),
            shoulder: or(r.shoulder, c.shoulder[t]),
            crossfall: or(r.crossfall, 2.0),
            pavement: or(r.pavement, r.layers.iter().map(Layer::depth).sum()),
            layer_slope: or(r.layer_slope, 0.0),
            ditch_depth: or(r.ditch_depth, 0.5),
            ditch_width: or(r.ditch_width, 0.5),
            ditch_slope: or(r.ditch_slope, 1.5).max(STEEPEST),
            cut_slope: or(r.cut_slope, 1.0).max(STEEPEST),
            fill_slope: or(r.fill_slope, 1.5).max(STEEPEST),
            cut_bench_height: step(r.cut_bench_height),
            cut_bench_width: pos(r.cut_bench_width, 3.0).max(MIN_BENCH),
            fill_bench_height: step(r.fill_bench_height),
            fill_bench_width: pos(r.fill_bench_width, 3.0).max(MIN_BENCH),
            bench_slope: r.bench_slope.filter(|v| v.is_finite()).unwrap_or(0.0).clamp(-50.0, 50.0),
            topsoil: or(r.topsoil, 0.0),
            interval: pos(r.interval, 20.0).max(MIN_INTERVAL),
            compaction: pos(r.compaction, 1.0),
        }
    }
}

/// Bir yandaki tasarım: eğim dışarı doğru (ondalık, + yükselir).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Side {
    pub slope: f64,
    pub widening: f64,
    /// tip kesitten, o istasyondaki
    pub median: f64,
    pub shoulder: f64,
}

/// Kurpun dever geçişi: `runoff[0]` boyunca 0 → tam dever (`full[0]`'da biter), çıkışta `runoff[1]` boyunca tersi.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bend {
    dir: f64,
    e: f64,
    state: Super,
    runoff: [f64; 2],
    full: [f64; 2],
    widening: f64,
    /// kurbun ikinci dairesi sonraki `Bend`'dir: arada tam değerden tam değere doğrusal geçilir
    linked: bool,
    /// dever elle verildiyse kendisi ve el kitabının istediği, %
    given: Option<[f64; 2]>,
}

/// Bir dairenin deveri, istasyonlar yolun başından.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Banking {
    /// dış yan çatı eğimindeyken ve yatayken; komşu kurbun geçişiyle birleşiyorsa yoktur
    pub entry: Option<[f64; 2]>,
    /// tam deverin başı ve sonu
    pub full: [f64; 2],
    /// dış yan yatayken ve çatı eğimindeyken
    pub exit: Option<[f64; 2]>,
    /// %
    pub e: f64,
}

/// Tasarım. İçerideki bütün istasyonlar yolun başından ölçülür; `start` yalnız gösterirken eklenir.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub start: f64,
    /// yolun içindeki eşitlikler; yeri yolun başından
    pub equations: Vec<Equation>,
    pub class: &'static RoadClass,
    pub used: Used,
    pub alignment: Alignment,
    pub profile: Profile,
    pub(crate) curve_correction: bool,
    pub(crate) layers: Vec<Layer>,
    /// istasyonları yolun başından; kamaları belli
    pub(crate) lane_changes: Vec<LaneChange>,
    pub(crate) depots: Vec<[f64; 2]>,
    types: Vec<TypeRange>,
    /// tipin başladığı yer, geçiş boyu, tip (yoksa yolun kendisi)
    stretches: Vec<(f64, f64, Option<usize>)>,
    parts: [Vec<Part>; 2],
    pub(crate) rules: Vec<SlopeRule>,
    /// tabakaların üstü; yüzeyle verilenleri [`Design::set_stratum`] bağlar
    pub(crate) strata: Vec<Top>,
    pub(crate) limits: Vec<Limit>,
    pub(crate) walls: [f64; 2],
    bends: Vec<Bend>,
    /// (istasyon, sol eğim, sağ eğim); arada doğrusal
    crossfall: Vec<[f64; 3]>,
}

fn round_up(v: f64, step: f64) -> f64 {
    (v / step - 1e-9).ceil() * step
}

impl Road {
    /// Uygulanan şev kuralları.
    pub fn rules(&self, u: &Used) -> Vec<SlopeRule> {
        if !self.slope_rules.is_empty() {
            return self.slope_rules.clone();
        }
        let rule = |cut, slope, bench_height, bench_width| SlopeRule {
            cut,
            slope,
            bench_height,
            bench_width,
            bench_slope: u.bench_slope,
            ..Default::default()
        };
        vec![
            rule(true, u.cut_slope, u.cut_bench_height, u.cut_bench_width),
            rule(false, u.fill_slope, u.fill_bench_height, u.fill_bench_width),
        ]
    }
}

/// Tabakanın üstü.
#[derive(Clone, Debug)]
pub enum Top {
    Depth(f64),
    Surface(std::sync::Arc<pegax_tin::Tin>),
}
impl PartialEq for Top {
    fn eq(&self, o: &Top) -> bool {
        match (self, o) {
            (Top::Depth(a), Top::Depth(b)) => a == b,
            (Top::Surface(a), Top::Surface(b)) => std::sync::Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

fn stretches(types: &[TypeRange], start: f64) -> Vec<(f64, f64, Option<usize>)> {
    let mut list: Vec<(f64, f64, f64, usize)> = types
        .iter()
        .enumerate()
        .filter(|(_, t)| t.s1 > t.s0 && t.s0.is_finite() && t.s1.is_finite())
        .map(|(i, t)| (t.s0 - start, t.s1 - start, if t.transition > 0.0 { t.transition } else { 0.0 }, i))
        .collect();
    list.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = vec![(f64::NEG_INFINITY, 0.0, None)];
    for (k, (a, b, by, i)) in list.iter().enumerate() {
        out.push((*a, *by, Some(*i)));
        let next = list.get(k + 1).map_or(f64::INFINITY, |n| n.0);
        if *b < next {
            out.push((*b, *by, None));
        }
    }
    out
}

impl Design {
    /// `s`'teki iki tip ve ikincinin payı.
    fn blend(&self, s: f64) -> [(Option<&TypeRange>, f64); 2] {
        let i = self.stretches.partition_point(|t| t.0 <= s).max(1) - 1;
        let of = |k: usize| self.stretches[k].2.map(|t| &self.types[t]);
        let (from, by, _) = self.stretches[i];
        let f = if by > 0.0 { ((s - from) / by).min(1.0) } else { 1.0 };
        [(if i > 0 { of(i - 1) } else { None }, 1.0 - f), (of(i), f)]
    }
    fn typed(&self, s: f64, own: f64, get: impl Fn(&TypeRange) -> Option<f64>) -> f64 {
        let value = |t: Option<&TypeRange>| t.and_then(&get).filter(|v| v.is_finite() && *v >= 0.0).unwrap_or(own);
        let [(a, fa), (b, fb)] = self.blend(s);
        if fa == 0.0 {
            value(b)
        } else {
            value(a) * fa + value(b) * fb
        }
    }
    /// Banketin dışındaki parçalar, geçişteki genişlikleriyle.
    pub fn parts(&self, s: f64, side: usize) -> Vec<Part> {
        fn of<'a>(t: Option<&'a TypeRange>, own: &'a [Vec<Part>; 2], side: usize) -> &'a [Part] {
            &t.and_then(|t| t.parts.as_ref()).unwrap_or(own)[side]
        }
        let good = |p: &&Part| p.width.is_finite() && p.width > 0.0;
        if self.types.is_empty() {
            return self.parts[side].iter().filter(good).cloned().collect();
        }
        let [(a, fa), (b, fb)] = self.blend(s);
        let mut out: Vec<Part> = of(b, &self.parts, side)
            .iter()
            .filter(good)
            .map(|p| Part { width: p.width * fb, height: p.height * fb, ..p.clone() })
            .collect();
        for (k, p) in of(a, &self.parts, side).iter().filter(good).enumerate().filter(|_| fa > 0.0) {
            match out.iter_mut().find(|q| q.kind == p.kind) {
                Some(q) => (q.width, q.height) = (q.width + p.width * fa, q.height + p.height * fa),
                None => out.insert(k.min(out.len()), Part { width: p.width * fa, height: p.height * fa, ..p.clone() }),
            }
        }
        out.retain(|p| p.width > 1e-9);
        out
    }
    /// Toprak işi platformunun dış kenarı: banket ve parçalar.
    pub fn outer(&self, s: f64, side: usize, q: &Side) -> f64 {
        self.half_width(q) + self.parts(s, side).iter().map(|p| p.width).sum::<f64>()
    }
    /// `i`. tabakanın üstünü yüzeye bağlar.
    pub fn set_stratum(&mut self, i: usize, top: std::sync::Arc<pegax_tin::Tin>) {
        if let Some(s) = self.strata.get_mut(i) {
            *s = Top::Surface(top);
        }
    }
    pub fn rules(&self) -> &[SlopeRule] {
        &self.rules
    }
    /// Bu yandaki sınırın eksenden uzaklığı.
    pub(crate) fn limit(&self, s: f64, side: usize) -> Option<f64> {
        let on = self.limits.iter().filter(|l| l.side == side && s >= l.s0 && s <= l.s1 && l.distance > 0.0);
        on.map(|l| l.distance).min_by(f64::total_cmp)
    }

    /// `ground(eksen) -> [(istasyon, kot)]`: kırmızı çizgi verilmemişse iki ucunun kotu kullanılır.
    pub fn new(r: &Road, ground: impl Fn(&Alignment) -> Vec<[f64; 2]>) -> Result<Design, Vec<Problem>> {
        let (class, used) = (standard::class(&r.class), Used::new(r));
        let v = used.speed;
        let auto_ls = |r: f64| {
            // R/3 ≤ A (Denklem 3-21) ⇒ Ls ≥ R/9
            if r <= at(&standard::RMAX_SPIRAL, v) {
                round_up(standard::ls_min(v, r).max(r / 9.0), 5.0)
            } else {
                0.0
            }
        };
        let alignment = Alignment::new(&r.pis, || round_up(standard::rmin(v, used.emax), 5.0), auto_ls)?;
        let start = Some(r.start).filter(|s| s.is_finite()).unwrap_or(0.0);
        let mut pvis: Vec<Pvi> = r.pvis.iter().map(|p| Pvi { s: p.s - start, ..*p }).collect();
        if pvis.len() < 2 {
            let g = ground(&alignment);
            let mut known = g.iter().filter(|p| !p[1].is_nan());
            let first = known.next().ok_or(vec![Problem::NoGround])?;
            let last = known.next_back().unwrap_or(first);
            let level = |s: f64, p: &[f64; 2]| Pvi { s, z: (p[1] * 100.0).round() / 100.0, l: None, ..Default::default() };
            pvis = vec![level(0.0, first), level(alignment.length, last)];
        }
        let equations: Vec<_> = r.equations.iter().map(|e| Equation { at: e.at - start, ..*e }).collect();
        let equations = station::within(&equations, 0.0, alignment.length);
        let auto = |g1: f64, g2: f64| {
            let k = at(if g2 < g1 { &standard::K_CREST } else { &standard::K_SAG }, v);
            let a = (g2 - g1).abs() * 100.0;
            // Tablo 3-18 ve Denklem 3-32
            if a < 1e-6 {
                0.0
            } else {
                round_up((k * a).max(0.6 * v), 10.0)
            }
        };
        if !r.fixed.is_empty() || pvis.iter().any(|p| p.grade.is_some()) {
            let fixed: Vec<[f64; 2]> = r.fixed.iter().map(|f| [f[0] - start, f[1]]).collect();
            pvis = Profile::held(&pvis, &fixed, auto)?;
        }
        let profile = Profile::new(&pvis, auto)?;
        let mut d = Design {
            start,
            equations,
            class,
            used,
            alignment,
            profile,
            curve_correction: r.curve_correction,
            layers: r.layers.clone(),
            lane_changes: r.lane_changes.iter().filter_map(|c| lane_change(c, start, v)).collect(),
            depots: r.depots.iter().filter(|d| (d.s + d.volume).is_finite()).map(|d| [d.s - start, d.volume]).collect(),
            types: r.types.clone(),
            stretches: stretches(&r.types, start),
            parts: r.parts.clone(),
            rules: r.rules(&used),
            strata: r.strata.iter().map(|s| Top::Depth(if s.depth.is_finite() { s.depth.max(0.0) } else { 0.0 })).collect(),
            limits: r.limits.iter().map(|l| Limit { s0: l.s0 - start, s1: l.s1 - start, ..*l }).collect(),
            walls: [r.wall_step.unwrap_or(0.5), r.wall_most.unwrap_or(8.0)],
            bends: vec![],
            crossfall: vec![],
        };
        d.bends = d.alignment.curves.iter().flat_map(|c| bends(c, &used, class, r)).collect();
        d.crossfall = crossfall(&d.bends, used.crossfall / 100.0);
        Ok(d)
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// İstasyonların kesintisiz arttığı bölümler, yolun başından.
    pub fn regions(&self) -> Vec<Region> {
        station::regions(&self.equations, 0.0, self.alignment.length, self.start)
    }

    /// İstasyondaki sol ve sağ yan.
    pub fn sides(&self, s: f64) -> [Side; 2] {
        let c = &self.crossfall;
        let i = c.partition_point(|n| n[0] <= s).clamp(1, c.len() - 1);
        let (a, b) = (&c[i - 1], &c[i]);
        let f = ((s - a[0]) / (b[0] - a[0]).max(1e-12)).clamp(0.0, 1.0);
        let mut out =
            [1, 2].map(|k| Side { slope: a[k] + (b[k] - a[k]) * f, widening: 0.0, median: self.used.median, shoulder: self.used.shoulder });
        for (i, b) in self.bends.iter().enumerate() {
            let [f0, f1] = b.full;
            let ramp = |d: f64, l: f64| if l > 0.0 { (1.0 - d / l).clamp(0.0, 1.0) } else { (d <= 0.0) as u8 as f64 };
            // iç yanda; dever geçişiyle birlikte açılır
            let before = i.checked_sub(1).is_some_and(|j| self.bends[j].linked);
            let l = [if before { 0.0 } else { b.runoff[0] }, if b.linked { 0.0 } else { b.runoff[1] }];
            let mut w = b.widening * ramp(f0 - s, l[0]).min(ramp(s - f1, l[1]));
            if b.linked && s > f1 && s < self.bends[i + 1].full[0] {
                let n = &self.bends[i + 1];
                w = b.widening + (n.widening - b.widening) * (s - f1) / (n.full[0] - f1);
            }
            let side = &mut out[(b.dir < 0.0) as usize];
            side.widening = side.widening.max(w);
        }
        for c in &self.lane_changes {
            let [t0, t1] = c.taper.map(|t| t.unwrap_or(MIN_TAPER));
            let part = (1.0 - (c.s0 - s) / t0).min(1.0 - (s - c.s1) / t1).clamp(0.0, 1.0);
            for (side, w) in out.iter_mut().zip(c.width) {
                side.widening += w * part;
            }
        }
        if !self.types.is_empty() {
            let [median, lanes, shoulder] = [
                self.typed(s, self.used.median, |t| t.median),
                self.typed(s, self.used.lanes, |t| t.lanes),
                self.typed(s, self.used.shoulder, |t| t.shoulder),
            ];
            for side in &mut out {
                (side.median, side.shoulder) = (median, shoulder);
                side.widening += lanes - self.used.lanes;
            }
        }
        for side in &mut out {
            side.widening = side.widening.max(-self.used.lanes);
        }
        out
    }

    /// Dever diyagramının köşeleri: istasyon, sol ve sağ yanın dışarı doğru eğimi (ondalık); arada doğrusal.
    pub fn crossfalls(&self) -> Vec<[f64; 3]> {
        let l = self.alignment.length;
        let end = |s: f64| {
            let [a, b] = self.sides(s);
            [s, a.slope, b.slope]
        };
        let inner = self.crossfall.iter().filter(|c| c[0] > 0.0 && c[0] < l).copied();
        std::iter::once(end(0.0)).chain(inner).chain([end(l)]).collect()
    }

    /// Genişliğin eğiminin değiştiği yerler (kurp genişletmesi ve kamalar), yolun içinde; sırasız.
    pub(crate) fn width_breaks(&self) -> Vec<f64> {
        let bends = self.bends.iter().filter(|b| b.widening > 0.0);
        let mut v: Vec<f64> = bends.flat_map(|b| [b.full[0] - b.runoff[0], b.full[0], b.full[1], b.full[1] + b.runoff[1]]).collect();
        v.extend(self.taper_ends());
        v.retain(|s| *s > 0.0 && *s < self.alignment.length);
        v
    }
    /// Ek şeritlerin kamalarının uçları.
    pub(crate) fn taper_ends(&self) -> impl Iterator<Item = f64> + '_ {
        self.lane_changes
            .iter()
            .flat_map(|c| {
                let [t0, t1] = c.taper.map(|t| t.unwrap_or(MIN_TAPER));
                [c.s0 - t0, c.s0, c.s1, c.s1 + t1]
            })
            .chain(self.stretches.iter().skip(1).flat_map(|t| [t.0, t.0 + t.1]))
    }

    /// Deverli daireler; çatı eğiminde kalan kurp yoktur.
    pub fn banking(&self) -> Vec<Banking> {
        let en = self.used.crossfall / 100.0;
        let bends: Vec<&Bend> = self.bends.iter().filter(|b| b.state != Super::Crown).collect();
        let joined = |i: usize| match (bends.get(i), bends.get(i + 1)) {
            (Some(a), Some(b)) => b.full[0] - steps(b, 0, en)[0].0 < a.full[1] + steps(a, 1, en)[0].0,
            _ => false,
        };
        let row = |(i, b): (usize, &&Bend)| {
            let entry = [b.full[0] - steps(b, 0, en)[0].0, b.full[0] - b.runoff[0]];
            let exit = [b.full[1] + b.runoff[1], b.full[1] + steps(b, 1, en)[0].0];
            Banking {
                entry: (i == 0 || !joined(i - 1)).then_some(entry),
                full: b.full,
                exit: (!joined(i)).then_some(exit),
                e: b.given.map_or((b.e * 1e11).round() / 1e9, |g| g[0]),
            }
        };
        bends.iter().enumerate().map(row).collect()
    }

    /// Her kurbun iki dairesindeki dever, %; çatı eğiminde kalanda 0. Tek dairede ikisi aynıdır.
    pub fn curve_rates(&self) -> Vec<[f64; 2]> {
        let rate = |b: &Bend| if b.state == Super::Crown { 0.0 } else { b.e * 100.0 };
        let mut out: Vec<[f64; 2]> = vec![];
        for (i, b) in self.bends.iter().enumerate() {
            match out.last_mut().filter(|_| i > 0 && self.bends[i - 1].linked) {
                Some(last) => last[1] = rate(b),
                None => out.push([rate(b); 2]),
            }
        }
        out
    }

    /// Elle verilen deverler: dairenin başı, sonu, deveri ve el kitabının istediği (%).
    pub(crate) fn given_banking(&self) -> impl Iterator<Item = ([f64; 2], f64, f64)> + '_ {
        self.bends.iter().filter_map(|b| b.given.map(|[e, need]| (b.full, e, need)))
    }

    /// Platform kenarının eksenden uzaklığı.
    pub fn half_width(&self, side: &Side) -> f64 {
        side.median + self.used.lanes + side.widening + side.shoulder
    }
}

fn lane_change(c: &LaneChange, start: f64, v: f64) -> Option<LaneChange> {
    let widest = c.width[0].abs().max(c.width[1].abs());
    let good = [c.s0, c.s1, widest].iter().all(|v| v.is_finite()) && c.s1 >= c.s0 && widest > 0.0;
    let length = |t: Option<f64>| Some(t.filter(|t| t.is_finite() && *t >= 0.0).unwrap_or(taper(v, widest)).max(MIN_TAPER));
    good.then(|| LaneChange { s0: c.s0 - start, s1: c.s1 - start, taper: c.taper.map(length), ..*c })
}

/// Kurbun daireleri; iki dairelide dever ve genişletme ara klotoid boyunca birinden ötekine geçer.
fn bends(c: &Curve, u: &Used, class: &RoadClass, r: &Road) -> Vec<Bend> {
    let given = &r.pis[c.at];
    if !c.compound() {
        return vec![bend(c, u, class, r, given.e)];
    }
    let mut a = bend(&Curve { cs: c.m1, ls2: c.lm, ..*c }, u, class, r, given.e);
    let mut b = bend(&Curve { r: c.r2, sc: c.m2, ls: c.lm, ..*c }, u, class, r, given.e2);
    a.linked = true;
    // dever farkı için gereken rakortman; ara klotoide sığmayan kısmı yatık (deveri az) dairededir
    let steep = if a.e >= b.e { &a } else { &b };
    let need = if steep.e > 0.0 { runoff(u, class, steep.e * 100.0) * (a.e - b.e).abs() / steep.e } else { 0.0 };
    let short = (need - c.lm).max(0.0);
    (a.full[1], b.full[0]) = (c.m1, c.m2);
    if a.e < b.e {
        a.full[1] = (c.m1 - short).max((c.sc + c.m1) / 2.0);
        a.full[0] = a.full[0].min(a.full[1]);
    } else {
        b.full[0] = (c.m2 + short).min((c.m2 + c.cs) / 2.0);
        b.full[1] = b.full[1].max(b.full[0]);
    }
    let gap = b.full[0] - a.full[1];
    (a.runoff[1], b.runoff[0]) = (a.runoff[1].max(gap), b.runoff[0].max(gap));
    vec![a, b]
}

/// Dever rakortmanı; `e` yüzde.
fn runoff(u: &Used, class: &RoadClass, e: f64) -> f64 {
    standard::lr(u.speed, e, if class.divided { 2.0 } else { 1.0 }, 3.5).max(1.0)
}

/// Elle verilebilen en büyük dever, %.
const MAX_BANK: f64 = 15.0;

fn bend(c: &Curve, u: &Used, class: &RoadClass, r: &Road, given: Option<f64>) -> Bend {
    let lanes = if class.divided { 2.0 } else { 1.0 };
    let (e, state) =
        if r.superelevation { standard::superelevation(u.speed, c.r, u.emax, u.crossfall) } else { (u.crossfall, Super::Crown) };
    let given = given.filter(|e| r.superelevation && e.is_finite() && *e >= 0.0).map(|e| e.min(MAX_BANK));
    let known = given.map(|g| [g, e]);
    let (e, state) = match given {
        Some(0.0) => (u.crossfall, Super::Crown),
        Some(e) => (e, Super::Full),
        None => (e, state),
    };
    // rakortman: klotoid boyunca (sığmazsa aliymandan başlar); klotoidsiz kurpta bir kısmı aliymanda (Tablo 3-15)
    let lr = runoff(u, class, e);
    let part = |ls: f64| if ls > 0.0 { (ls.max(lr), 0.0) } else { (lr, (1.0 - standard::lr_on_tangent(u.speed, lanes)) * lr) };
    let [(runoff_in, inside_in), (runoff_out, inside_out)] = [part(c.ls), part(c.ls2)];
    let mid = (c.sc + c.cs) / 2.0;
    let widening = if r.widening { standard::widening(c.r, u.speed, u.lanes * 2.0 / lanes, "WB-12", 2) * lanes } else { 0.0 };
    Bend {
        dir: c.dir,
        e: e / 100.0,
        state,
        runoff: [runoff_in, runoff_out],
        full: [(c.sc + inside_in).min(mid), (c.cs - inside_out).max(mid)],
        widening: if widening.is_nan() { 0.0 } else { widening },
        linked: false,
        given: known,
    }
}

/// Girişte (0) ya da çıkışta (1) tam deverden uzaklıklar ve dış yanın oradaki eğimi: çatı kalkmaya başlar, iki yan eşitlenir.
fn steps(b: &Bend, end: usize, en: f64) -> [(f64, f64); 2] {
    let runoff = b.runoff[end];
    let per = if b.e > 0.0 { runoff / b.e } else { 0.0 };
    [(runoff + per * en, -en), (per * (b.e - en).max(0.0), en.min(b.e))]
}

/// Kurplar arasında çatı eğimine dönülür; geçişleri çakışan iki kurp arasında tam deverden tam devere doğrusal dönülür.
fn crossfall(bends: &[Bend], en: f64) -> Vec<[f64; 3]> {
    // dış yanın eğimi `q` iken iki yan
    let node = |b: &Bend, s: f64, q: f64| {
        let inner = -q.max(en);
        if b.dir > 0.0 {
            [s, inner, q]
        } else {
            [s, q, inner]
        }
    };
    let bends: Vec<&Bend> = bends.iter().filter(|b| b.state != Super::Crown).collect();
    let steps = |b: &Bend, end: usize| steps(b, end, en);
    let mut out: Vec<[f64; 3]> = vec![];
    for (i, b) in bends.iter().enumerate() {
        let start = b.full[0] - steps(b, 0)[0].0;
        let prev_end = i.checked_sub(1).map(|j| bends[j].full[1] + steps(bends[j], 1)[0].0);
        if prev_end.is_none_or(|e| e <= start) {
            if let Some(p) = i.checked_sub(1).map(|j| bends[j]) {
                out.extend(steps(p, 1).iter().rev().map(|(d, q)| node(p, p.full[1] + d, *q)));
            }
            out.extend(steps(b, 0).map(|(d, q)| node(b, b.full[0] - d, q)));
        }
        out.extend(b.full.map(|s| node(b, s, b.e)));
    }
    if let Some(b) = bends.last() {
        out.extend(steps(b, 1).iter().rev().map(|(d, q)| node(b, b.full[1] + d, *q)));
    }
    if out.is_empty() {
        out = vec![[0.0, -en, -en], [1.0, -en, -en]];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn design(pis: &[(f64, f64, Option<f64>, Option<f64>)], f: impl Fn(&mut Road)) -> Design {
        let pis = pis.iter().map(|p| Pi { x: p.0, y: p.1, r: p.2, ls: p.3, ls2: None, ..Default::default() }).collect();
        let mut r = Road {
            pis,
            pvis: vec![Pvi { s: 0.0, z: 100.0, l: None, ..Default::default() }, Pvi { s: 1000.0, z: 110.0, l: None, ..Default::default() }],
            ..Default::default()
        };
        f(&mut r);
        Design::new(&r, |_| vec![]).unwrap()
    }

    #[test]
    fn suggestions_come_from_the_handbook() {
        let d = design(&[(0.0, 0.0, None, None), (500.0, 0.0, None, None), (900.0, 300.0, None, None)], |r| r.speed = Some(70.0));
        let c = d.alignment.curves[0];
        // Vt 70, %8 → R 170; Ls = max(√(4,8·170), 0,0214·70³/(170·1,2), 170/9) = 35,98 → 40
        assert_eq!((c.r, c.ls), (170.0, 40.0));
        assert_eq!((d.used.lanes, d.used.shoulder, d.used.median, d.used.max_grade), (3.5, 1.5, 0.0, 7.0));
        let b = design(&[(0.0, 0.0, None, None), (500.0, 0.0, None, None)], |r| r.class = "B".into());
        assert_eq!((b.used.lanes, b.used.shoulder, b.used.median), (7.0, 2.5, 3.0));
    }

    /// Sol kurpta sağ yan yükselir; geçiş klotoid başında yataydan geçer, eğimler her yerde süreklidir.
    #[test]
    fn superelevation_runs_through_the_spiral() {
        let pis = [
            (0.0, 0.0, None, None),
            (500.0, 0.0, Some(200.0), Some(60.0)),
            (900.0, 400.0, Some(200.0), Some(60.0)),
            (1400.0, 400.0, None, None),
        ];
        let d = design(&pis, |r| r.speed = Some(60.0));
        let c = &d.alignment.curves;
        let e = standard::superelevation(60.0, 200.0, 8.0, 2.0).0 / 100.0;
        let [l, r] = d.sides((c[0].sc + c[0].cs) / 2.0);
        assert!((l.slope + e).abs() < 1e-12 && (r.slope - e).abs() < 1e-12);
        assert!(l.widening > 0.0 && r.widening == 0.0);
        let [l, r] = d.sides(c[0].ts);
        assert!((l.slope + 0.02).abs() < 1e-12 && r.slope.abs() < 1e-12, "{l:?} {r:?}");
        let [l, r] = d.sides((c[1].sc + c[1].cs) / 2.0);
        assert!((l.slope - e).abs() < 1e-12 && (r.slope + e).abs() < 1e-12);
        assert_eq!(d.sides(0.0).map(|s| s.slope), [-0.02, -0.02]);
        let mut last = d.sides(0.0);
        let mut s = 0.0;
        while s < d.alignment.length {
            s += 0.1;
            let now = d.sides(s);
            for i in 0..2 {
                assert!((now[i].slope - last[i].slope).abs() < 5e-4, "{s}");
                assert!((now[i].widening - last[i].widening).abs() < 5e-2, "{s}");
            }
            last = now;
        }
    }

    /// Elle verilen dever tam olarak uygulanır, 0 çatıyı bırakır; el kitabınınkinden az ya da azamiden çoksa bildirilir.
    #[test]
    fn given_superelevation() {
        use crate::check::{check, Rule};
        let of = |e: Option<f64>, on: bool| {
            let pis = [(0.0, 0.0, None, None), (500.0, 0.0, Some(200.0), Some(60.0)), (900.0, 400.0, None, None)];
            design(&pis, |r| (r.speed, r.pis[1].e, r.superelevation) = (Some(60.0), e, on))
        };
        let rules = |d: &Design| -> Vec<(Rule, Vec<f64>)> {
            let ours = |r: &Rule| matches!(r, Rule::SuperelevationLow | Rule::SuperelevationHigh);
            check(d).into_iter().filter(|i| ours(&i.rule)).map(|i| (i.rule, i.values)).collect()
        };
        let need = standard::superelevation(60.0, 200.0, 8.0, 2.0).0;
        let mid = |d: &Design| d.sides((d.alignment.curves[0].sc + d.alignment.curves[0].cs) / 2.0).map(|s| s.slope);
        let d = of(Some(3.5), true);
        assert!((mid(&d)[0] + 0.035).abs() < 1e-12 && (mid(&d)[1] - 0.035).abs() < 1e-12);
        assert_eq!(rules(&d), [(Rule::SuperelevationLow, vec![3.5, need])]);
        // geçiş: dış yan `entry[0]`'da çatı eğiminde, `entry[1]`'de yatay, `full[0]`'da tam deverde
        let b = d.banking()[0];
        for (s, q) in
            b.entry.unwrap().into_iter().zip([-0.02, 0.0]).chain([(b.full[0], 0.035)]).chain(b.exit.unwrap().into_iter().zip([0.0, -0.02]))
        {
            assert!((d.sides(s)[1].slope - q).abs() < 1e-12, "{s} {q}");
        }
        assert!((b.e - 3.5).abs() < 1e-12 && d.sides(b.entry.unwrap()[0] - 1.0)[1].slope == -0.02);
        assert_eq!(rules(&of(Some(9.0), true)), [(Rule::SuperelevationHigh, vec![9.0, 8.0])]);
        assert_eq!(mid(&of(Some(0.0), true)), [-0.02, -0.02]);
        assert_eq!(rules(&of(Some(0.0), true)), [(Rule::SuperelevationLow, vec![0.0, need])]);
        assert_eq!(mid(&of(Some(5.0), false)), [-0.02, -0.02]);
        assert_eq!(rules(&of(None, true)), []);
        assert_eq!(rules(&of(Some(need), true)), []);
        assert_eq!(mid(&of(Some(need), true)), mid(&of(None, true)));
    }

    /// Art arda ters kurplar: araya çatı eğimi girmeden tam deverden tam devere düzlem olarak dönülür.
    #[test]
    fn reverse_curves_rotate_through_level() {
        let pis = [
            (0.0, 0.0, None, None),
            (300.0, 0.0, Some(200.0), Some(60.0)),
            (480.0, 180.0, Some(200.0), Some(60.0)),
            (900.0, 180.0, None, None),
        ];
        let d = design(&pis, |r| r.speed = Some(60.0));
        let c = &d.alignment.curves;
        let mid = (c[0].cs + c[1].sc) / 2.0;
        assert!(d.sides(mid).iter().all(|s| s.slope.abs() < 1e-9));
        for i in 0..=100 {
            let [l, r] = d.sides(c[0].cs + (c[1].sc - c[0].cs) * i as f64 / 100.0);
            assert!((l.slope + r.slope).abs() < 1e-9);
        }
    }

    /// Yumurta eğrisi: her dairede kendi deveri ve genişletmesi, ara klotoidde doğrusal geçiş; hiçbir yerde sıçrama yok.
    #[test]
    fn superelevation_of_a_two_radius_curve() {
        for (r1, r2, lm) in [(250.0, 120.0, 50.0), (120.0, 250.0, 50.0), (250.0, 120.0, 0.0), (120.0, 250.0, 0.0), (120.0, 250.0, 5.0)] {
            let mut pis: Vec<Pi> = [(0.0, 0.0), (600.0, 0.0), (600.0, 700.0)].map(|p| Pi { x: p.0, y: p.1, ..Default::default() }).into();
            pis[1] = Pi { r: Some(r1), r2: Some(r2), ls: Some(50.0), lm: Some(lm), ..pis[1] };
            let pvis =
                vec![Pvi { s: 0.0, z: 100.0, l: None, ..Default::default() }, Pvi { s: 1000.0, z: 110.0, l: None, ..Default::default() }];
            let d = Design::new(&Road { pis, pvis, speed: Some(60.0), ..Default::default() }, |_| vec![]).unwrap();
            let c = d.alignment.curves[0];
            let e = |r: f64| standard::superelevation(60.0, r, 8.0, 2.0).0 / 100.0;
            let w = |r: f64| standard::widening(r, 60.0, 7.0, "WB-12", 2);
            assert!(e(120.0) > e(250.0) && w(120.0) > w(250.0));
            // dairelerin birleşmeden uzak yarısı
            for (s, r) in [(c.sc + (c.m1 - c.sc) * 0.45, r1), (c.cs - (c.cs - c.m2) * 0.45, r2)] {
                let [l, q] = d.sides(s);
                assert!((l.slope + e(r)).abs() < 1e-9 && (q.slope - e(r)).abs() < 1e-9, "{r} {q:?} {}", e(r));
                assert!((l.widening - w(r)).abs() < 1e-9 && q.widening == 0.0);
            }
            if lm > 0.0 {
                let [l, q] = d.sides((d.bends[0].full[1] + d.bends[1].full[0]) / 2.0);
                assert!((q.slope - (e(r1) + e(r2)) / 2.0).abs() < 1e-9 && (l.widening - (w(r1) + w(r2)) / 2.0).abs() < 1e-9);
            }
            // sert dairede dever baştan sona tamdır
            let hard = if r1 < r2 { c.m1 } else { c.m2 };
            assert!((d.sides(hard)[1].slope - e(120.0)).abs() < 1e-9);
            // ara klotoid kısaysa geçiş yatık dairede tamamlanır: gereken rakortmandan kısa olamaz
            let need = runoff(&d.used, d.class, e(120.0) * 100.0) * (e(120.0) - e(250.0)) / e(120.0);
            assert!(d.bends[1].full[0] - d.bends[0].full[1] >= need.max(lm) - 1e-9);
            let mut last = d.sides(0.0);
            for i in 1..(d.alignment.length * 10.0) as usize {
                let now = d.sides(i as f64 / 10.0);
                for k in 0..2 {
                    assert!((now[k].slope - last[k].slope).abs() < 5e-4 && (now[k].widening - last[k].widening).abs() < 5e-2, "{i}");
                }
                last = now;
            }
        }
    }

    /// Cep: kamada doğrusal açılır, kurp genişletmesine eklenir; daralma şeritten çok olamaz.
    #[test]
    fn lane_changes() {
        // 60 km/sa: 60²·3,5/155 = 81,29 m; 80 km/sa: 80·3,5/1,6 = 175 m
        assert!((taper(60.0, 3.5) - 81.290_322_580_645_16).abs() < 1e-9 && taper(80.0, -3.5) == 175.0);
        let bus = LaneChange { width: [0.0, 3.0], s0: 1200.0, s1: 1250.0, taper: [Some(20.0), None] };
        let pis = [(0.0, 0.0, None, None), (1000.0, 0.0, None, None)];
        let d = design(&pis, |r| (r.start, r.speed, r.lane_changes) = (1000.0, Some(60.0), vec![bus]));
        let out = taper(60.0, 3.0);
        for (s, w) in [(180.0, 0.0), (190.0, 1.5), (200.0, 3.0), (225.0, 3.0), (250.0, 3.0), (250.0 + out / 4.0, 2.25), (250.0 + out, 0.0)]
        {
            let [l, r] = d.sides(s);
            assert!((r.widening - w).abs() < 1e-9 && l.widening == 0.0, "{s}");
        }
        let narrow = LaneChange { width: [-100.0, -1.0], s0: 100.0, s1: 200.0, taper: [Some(0.0); 2] };
        let d = design(&pis, |r| r.lane_changes = vec![narrow]);
        assert_eq!(d.sides(150.0).map(|q| d.half_width(&q)), [1.5, 4.0]);
        let curve = [(0.0, 0.0, None, None), (500.0, 0.0, Some(200.0), Some(60.0)), (900.0, 400.0, None, None)];
        let plain = design(&curve, |r| r.speed = Some(60.0));
        let wide = design(&curve, |r| {
            (r.speed, r.lane_changes) = (Some(60.0), vec![LaneChange { width: [2.0, 0.0], s0: 0.0, s1: 900.0, ..narrow }])
        });
        let mid = (plain.alignment.curves[0].sc + plain.alignment.curves[0].cs) / 2.0;
        assert!(plain.sides(mid)[0].widening > 0.0 && (wide.sides(mid)[0].widening - plain.sides(mid)[0].widening - 2.0).abs() < 1e-12);
        // ters verilmiş, boş ya da anlamsız olan yok sayılır
        let bad =
            [(5.0, 1.0, 3.0), (1.0, 5.0, 0.0), (f64::NAN, 5.0, 3.0)].map(|(s0, s1, w)| LaneChange { width: [w, 0.0], s0, s1, ..narrow });
        assert!(design(&pis, |r| r.lane_changes = bad.to_vec()).lane_changes.is_empty());
    }

    /// Başlangıç km'si yalnız etikettir: aynı yerdeki aynı yol.
    #[test]
    fn start_station_moves_only_the_labels() {
        let pis = [(0.0, 0.0, None, None), (500.0, 0.0, None, None), (900.0, 300.0, None, None)];
        let shift = |start: f64| {
            design(&pis, |r| {
                r.start = start;
                r.pvis = [(0.0, 100.0), (300.0, 104.0), (850.0, 101.0)]
                    .map(|p| Pvi { s: start + p.0, z: p.1, l: None, ..Default::default() })
                    .into();
            })
        };
        assert_eq!(shift(12_500.0), Design { start: 12_500.0, ..shift(0.0) });
    }

    /// Anlamsız palye ayarı sayısız basamak üretmez; 0 ve boş, palyesizdir.
    #[test]
    fn bench_settings_are_bounded() {
        let used = |h, w, e| {
            let r = Road {
                cut_bench_height: h,
                fill_bench_height: h,
                cut_bench_width: w,
                fill_bench_width: w,
                bench_slope: e,
                ..Default::default()
            };
            let u = Used::new(&r);
            assert_eq!((u.cut_bench_height, u.cut_bench_width), (u.fill_bench_height, u.fill_bench_width));
            (u.cut_bench_height, u.cut_bench_width, u.bench_slope)
        };
        assert_eq!(used(None, None, None), (0.0, 3.0, 0.0));
        assert_eq!(used(Some(0.0), Some(4.0), Some(-3.0)), (0.0, 4.0, -3.0));
        assert_eq!(used(Some(1e-9), Some(1e-9), Some(1e9)), (0.5, 0.5, 50.0));
        assert_eq!(used(Some(-5.0), Some(f64::NAN), Some(f64::NAN)), (0.0, 3.0, 0.0));
    }
}
