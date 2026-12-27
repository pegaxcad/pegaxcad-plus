//! Aşamalı kazı: temel, platform, hendek, yol terasmanı ve geri dolgu. Her aşama öncekinin yüzeyinden başlar.
//!
//! Aşamanın yüzeyi, alanlarının kazı yüzeylerinin en altı ile dolgu yüzeylerinin en üstü arasındadır; kesişen alanların ortak
//! hacmi böylece bir kez sayılır. Hacim kare ağın hücre ortalarından toplanır, `pit` ve `grading` ile aynı yöntemdir.

use crate::earthwork::read;
use crate::pit::{grow, Fault};
use crate::raster::{box_of, dist, inside, nearest, ring, signed_area, Raster, P2};
use crate::slope::{walk, Place, SlopeRule};
use pegax_geom::math::{atan2, cos, hypot, sin};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

const CELLS: f64 = 250_000.0;
const FINE: f64 = 0.05;
/// Şevin arandığı en büyük uzaklık, m.
const REACH: f64 = 400.0;
/// Kurallı şevde kenar boyunca kesitlerin arası, m; köşede açı aralığı.
const STEP: f64 = 2.0;
/// Bu yükseklikten derin iksasız dik kenar uyarılır.
pub const SHORE_FROM: f64 = 1.5;

/// Bir kenarın (tabanın `edge`. kenarı) alandakinden farklı şevi.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EdgeSlope {
    pub edge: usize,
    pub slope: Option<f64>,
    pub bench_height: Option<f64>,
    pub bench_width: Option<f64>,
    /// iksalı dik kenar: dışında kazı yoktur
    pub shored: bool,
    /// iksasız dik kenar
    pub vertical: bool,
}

/// Kazıya inen rampa: `edge` kenarının `at` (0–1) yerinden dışarı, kenara dik yönden `turn` derece sapar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ramp {
    pub edge: usize,
    pub at: f64,
    pub width: f64,
    /// %
    pub grade: f64,
    pub turn: f64,
}

/// Kademeli tabanın alt alanı.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Step {
    pub ring: Vec<P2>,
    pub level: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    /// yalnız kazar; taban çalışma payıyla büyür
    #[default]
    Foundation,
    /// kazar ve doldurur
    Platform,
    /// çizgi boyunca kazar; köşe kotları taban kotudur
    Trench,
    /// çizgi boyunca kazar ve doldurur: hat ve şevleri
    Line,
}
impl Kind {
    /// Açık çizgi boyunca mı?
    pub fn runs(self) -> bool {
        matches!(self, Kind::Trench | Kind::Line)
    }
    pub fn fills(self) -> bool {
        matches!(self, Kind::Platform | Kind::Line)
    }
}

/// Özel şevin bir satırı: `width` sıfırsa şev (`slope` yatay/düşey, `height` yükseklik), değilse palye (`grade` %, artı içe).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub slope: f64,
    pub height: f64,
    pub width: f64,
    pub grade: f64,
}
/// Şev tanımı (PegaXCAD Android `Grading.Slope`): tek oran, her `bench_height` metrede palyeli ya da satır satır özel.
/// Özel şevde son şev satırı zemine kadar sürer; ondan sonraki satırlar sayılmaz.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Shape {
    pub slope: f64,
    pub bench_height: f64,
    pub bench_width: f64,
    /// palyenin eğimi, %; artı içe (yamaca doğru alçalır)
    pub bench_grade: f64,
    pub rows: Vec<Row>,
}
impl Shape {
    pub fn plain(slope: f64) -> Shape {
        Shape { slope, ..Default::default() }
    }
    fn valid(&self) -> bool {
        let good = |v: f64, hi: f64| (0.0..=hi).contains(&v);
        let tilt = |v: f64| (-50.0..=50.0).contains(&v);
        good(self.slope, 20.0)
            && good(self.bench_height, 100.0)
            && good(self.bench_width, 100.0)
            && tilt(self.bench_grade)
            && self.rows.len() <= 100
            && self.rows.iter().all(|r| good(r.slope, 20.0) && good(r.height, 1000.0) && good(r.width, 1000.0) && tilt(r.grade))
            && (self.rows.is_empty() || self.rows.iter().any(|r| r.width == 0.0))
    }
    fn profile(&self) -> Profile {
        if self.rows.is_empty() && (self.bench_grade == 0.0 || self.bench_height <= 0.0 || self.bench_width <= 0.0) {
            return plain(self.slope, [self.bench_height, self.bench_width]);
        }
        let mut path = vec![[0.0, 0.0]];
        let mut step = |d: f64, h: f64| {
            let p = path[path.len() - 1];
            path.push([p[0] + d, p[1] + h]);
            p[0] + d
        };
        let bench = |width: f64, grade: f64| (width, -width * grade / 100.0);
        let tail = if self.rows.is_empty() {
            let (d, h) = bench(self.bench_width, self.bench_grade);
            // dik şevli palyelerde yatayda yalnız palyeler ilerler
            while step(self.bench_height * self.slope, self.bench_height) < REACH {
                step(d, h);
            }
            self.slope
        } else {
            let last = self.rows.iter().rposition(|r| r.width == 0.0).unwrap_or(0);
            for r in &self.rows[..last] {
                let (d, h) = if r.width > 0.0 { bench(r.width, r.grade) } else { (r.height * r.slope, r.height) };
                step(d, h);
            }
            self.rows[last].slope
        };
        if tail > 0.0 {
            step(REACH, REACH / tail);
        } else {
            step(0.0, WALL);
        }
        path
    }
}
/// Hattın sağ yanı soldan farklıysa şevleri; boş olan soldakinin aynısıdır.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Right {
    pub cut: Option<Shape>,
    pub fill: Option<Shape>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Area {
    pub name: String,
    pub kind: Kind,
    pub ring: Vec<P2>,
    /// temelin alt kotu, platformun kotu; hendekte köşe kotu olmayan yerler
    pub level: Option<f64>,
    /// platformun akış yönü (kuzeyden saat yönünde derece) ve eğimi (%); `level` ortasındaki kottur
    pub fall: f64,
    pub drain: f64,
    /// grobeton kalınlığı: taban bu kadar daha iner
    pub lean: f64,
    /// çalışma payı
    pub gap: f64,
    /// hendeğin ekseni (x, y, taban kotu) ve taban genişliği
    pub path: Vec<[f64; 3]>,
    pub width: f64,
    /// kazı ve dolgu şevi, yatay/düşey
    pub slope: f64,
    pub fill_slope: f64,
    pub bench_height: f64,
    pub bench_width: f64,
    /// boşsa yukarıdaki ölçüler; doluysa yol modülündeki kurallar
    pub rules: Vec<SlopeRule>,
    pub edges: Vec<EdgeSlope>,
    pub steps: Vec<Step>,
    pub ramps: Vec<Ramp>,
    /// köşelerin (`ring` ya da `path`) kotları; boş köşe, kotu verilmiş iki komşusu arasında uzunlukla doğrusaldır.
    /// Hiçbiri verilmemişse `level`, hatta `path`'in kendi kotları geçerlidir.
    pub levels: Vec<Option<f64>>,
    /// hattın eksenden sola ve sağa genişliği; boşsa iki yana `width`'in yarısı
    pub widths: Option<[f64; 2]>,
    /// tam şev tanımları; boşsa `slope`, `bench_*` ve `fill_slope`
    pub cut_shape: Option<Shape>,
    pub fill_shape: Option<Shape>,
    pub right: Right,
}
impl Default for Area {
    fn default() -> Area {
        Area {
            name: String::new(),
            kind: Kind::Foundation,
            ring: vec![],
            level: None,
            fall: 0.0,
            drain: 0.0,
            lean: 0.0,
            gap: 0.0,
            path: vec![],
            width: 0.0,
            slope: 1.0,
            fill_slope: 1.5,
            bench_height: 0.0,
            bench_width: 0.0,
            rules: vec![],
            edges: vec![],
            steps: vec![],
            ramps: vec![],
            levels: vec![],
            widths: None,
            cut_shape: None,
            fill_shape: None,
            right: Right::default(),
        }
    }
}

/// Eksik kotlar, verilmiş komşuların arasında çizgi boyunca doğrusal; kapalı çizgide başa döner. Hiç kot yoksa boş.
pub fn filled(points: &[P2], closed: bool, levels: &[Option<f64>]) -> Option<Vec<f64>> {
    let n = points.len();
    let known = |i: usize| levels.get(i).copied().flatten().filter(|z| z.is_finite());
    let given: Vec<usize> = (0..n).filter(|i| known(*i).is_some()).collect();
    let (first, last) = (*given.first()?, *given.last()?);
    let mut out: Vec<f64> = (0..n).map(|i| known(i).unwrap_or(f64::NAN)).collect();
    let gap = |i: usize| dist(points[i % n], points[(i + 1) % n]);
    let mut between = |a: usize, b: usize| {
        let whole: f64 = (a..b).map(gap).sum();
        let (from, to) = (out[a % n], out[b % n]);
        let mut s = 0.0;
        for i in a + 1..b {
            s += gap(i - 1);
            out[i % n] = from + (to - from) * if whole > 0.0 { s / whole } else { 0.0 };
        }
    };
    given.windows(2).for_each(|w| between(w[0], w[1]));
    if closed {
        between(last, first + n);
    } else {
        // uçların dışında en yakın kot sürer
        let (a, b) = (out[first], out[last]);
        out[..first].fill(a);
        out[last + 1..].fill(b);
    }
    Some(out)
}
/// Çokgenin sınırında `p`'ye en yakın yerin kotu, kenarda doğrusal.
fn along_ring(ring: &[P2], z: &[f64], p: P2) -> f64 {
    let (q, i) = nearest(ring, p);
    let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
    let l = dist(a, b);
    z[i] + (z[(i + 1) % ring.len()] - z[i]) * if l > 0.0 { dist(a, q) / l } else { 0.0 }
}
/// Köşe kotlu tabanın içi: köşelerden kurulan, kenarları Delaunay'a çevrilmiş üçgenler.
fn facets(ring: &[P2], z: &[f64]) -> Vec<[[f64; 3]; 3]> {
    let flat: Vec<f64> = ring.iter().flatten().copied().collect();
    let mut t: Vec<[usize; 3]> =
        pegax_geom::triangulate::ear_clip(&flat).chunks_exact(3).map(|t| [t[0] as usize, t[1] as usize, t[2] as usize]).collect();
    let turn = |a: usize, b: usize, c: usize| {
        let (a, b, c) = (ring[a], ring[b], ring[c]);
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let around = |a: usize, b: usize, c: usize, d: usize| {
        let o = ring[d];
        let [a, b, c] = [a, b, c].map(|i| [ring[i][0] - o[0], ring[i][1] - o[1]]);
        let q = |p: P2| p[0] * p[0] + p[1] * p[1];
        q(a) * (b[0] * c[1] - c[0] * b[1]) - q(b) * (a[0] * c[1] - c[0] * a[1]) + q(c) * (a[0] * b[1] - b[0] * a[1])
    };
    let n = ring.len();
    for _ in 0..n * n {
        let mut flipped = false;
        let mut sides = std::collections::HashMap::new();
        for (k, v) in t.iter().enumerate() {
            sides.extend((0..3).map(|e| ((v[e], v[(e + 1) % 3]), (k, v[(e + 2) % 3]))));
        }
        let mut list: Vec<_> = sides.iter().filter(|s| s.0 .0 < s.0 .1).map(|s| (*s.0, *s.1)).collect();
        list.sort_unstable();
        for ((a, b), (k, c)) in list {
            let Some(&(m, d)) = sides.get(&(b, a)) else { continue };
            let size = dist(ring[a], ring[b]).powi(4).max(1e-12);
            if around(a, b, c, d) > size * 1e-9 && turn(c, a, d) > 0.0 && turn(d, b, c) > 0.0 {
                (t[k], t[m]) = ([c, a, d], [d, b, c]);
                flipped = true;
                break;
            }
        }
        if !flipped {
            break;
        }
    }
    t.iter().map(|t| t.map(|i| [ring[i][0], ring[i][1], z[i]])).collect()
}

/// Aşama. `backfill`: önceki kazı aşamalarının açtığı çukuru, yapıların dışında, onlardan önceki yüzeye kadar doldurur.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stage {
    pub name: String,
    pub backfill: bool,
    pub areas: Vec<Area>,
}

/// Şevin dışarı doğru çizgisi: (uzaklık, tabandan yükseklik), ikisi de azalmaz.
type Profile = Vec<P2>;
/// Dik iksalı kenar: dışında kazı yok.
const WALL: f64 = 1e9;

fn plain(slope: f64, bench: P2) -> Profile {
    let mut path = vec![[0.0, 0.0]];
    if slope <= 0.0 {
        return vec![[0.0, 0.0], [0.0, WALL]];
    }
    crate::slope::slope(
        &mut path,
        REACH,
        1.0,
        slope,
        if bench[0] > 0.0 { [bench[0].max(0.1), bench[1].max(0.0)] } else { [0.0, 0.0] },
        0.0,
    );
    path
}
/// İki şevin arasındaki (`t`: 0 ilki, 1 ikincisi) şevin `d` uzaklıktaki yüksekliği: aynı yükseklikte uzaklıklar karıştırılır.
fn mixed(a: &Profile, b: &Profile, t: f64, d: f64) -> f64 {
    if d <= 0.0 {
        return 0.0;
    }
    if t <= 0.0 || a == b {
        return along(a, d);
    }
    if t >= 1.0 {
        return along(b, d);
    }
    // ters eğimli palyede yükseklik uzaklıkla azalır; orada yükseklikler karıştırılır
    if [a, b].iter().any(|p| p.windows(2).any(|w| w[1][1] < w[0][1])) {
        let (p, q) = (along(a, d), along(b, d));
        return (p + (q - p) * t).min(WALL);
    }
    // yüksekliğin [en yakın, en uzak] yeri: palyede ikisi ayrıdır
    let run = |p: &Profile, h: f64| {
        let i = p.partition_point(|q| q[1] < h);
        let near = match i {
            0 => p[0][0],
            i if i == p.len() => p[i - 1][0],
            i => p[i - 1][0] + (p[i][0] - p[i - 1][0]) * (h - p[i - 1][1]) / (p[i][1] - p[i - 1][1]),
        };
        let far = p[i..].iter().take_while(|q| q[1] <= h).last().map_or(near, |q| q[0]);
        [near, far.max(near)]
    };
    let mut hs: Vec<f64> = a.iter().chain(b).map(|p| p[1]).collect();
    hs.sort_by(f64::total_cmp);
    hs.dedup();
    let at = |h: f64| {
        let ([a0, a1], [b0, b1]) = (run(a, h), run(b, h));
        [a0 + (b0 - a0) * t, a1 + (b1 - a1) * t]
    };
    let mut last = (0.0, 0.0);
    for h in hs {
        let [near, far] = at(h);
        if d < near {
            return last.1 + (h - last.1) * (d - last.0) / (near - last.0);
        }
        if d <= far {
            return h;
        }
        last = (far, h);
    }
    last.1
}
fn along(p: &Profile, d: f64) -> f64 {
    if d <= 0.0 {
        return 0.0;
    }
    let i = p.partition_point(|q| q[0] <= d);
    if i == 0 {
        return 0.0;
    }
    let Some(b) = p.get(i) else { return if p[i - 1][1] >= WALL { WALL } else { p[i - 1][1] } };
    let a = p[i - 1];
    // düşey kısmın üstünde
    if a[1] >= WALL {
        return WALL;
    }
    a[1] + (b[1] - a[1]) * (d - a[0]) / (b[0] - a[0])
}

/// Bir kenarın dışı: kenar boyunca (0–1) örneklenmiş şevler. Duvarsa boş.
struct Edge {
    a: P2,
    b: P2,
    /// dışa bakan birim dik
    n: P2,
    samples: Vec<(f64, Profile)>,
}
impl Edge {
    fn wall(&self) -> bool {
        self.samples.is_empty()
    }
}
/// Taban ve çevresindeki şevler.
type Fan = (P2, f64, f64, Profile, Profile);
struct Bowl {
    ring: Vec<P2>,
    level: f64,
    /// tabanın ortası ve eğimi
    mid: P2,
    tilt: P2,
    /// köşe kotları verilmişse tabanın köşelerinin kotu ve içinin üçgenleri
    corners: Vec<f64>,
    facets: Vec<[[f64; 3]; 3]>,
    edges: Vec<Edge>,
    /// köşenin yelpazesi: köşe, iki dikin açısı ve dönüş; iki yanın şevi
    fans: Vec<Option<Fan>>,
    up: bool,
}
impl Bowl {
    /// Sınırdaki yerin kotu: `i`. kenarda `t` (0–1).
    fn foot(&self, i: usize, t: f64, p: P2) -> f64 {
        match self.corners.len() {
            0 => self.floor(p),
            n => self.corners[i] + (self.corners[(i + 1) % n] - self.corners[i]) * t,
        }
    }
    fn floor(&self, p: P2) -> f64 {
        if !self.corners.is_empty() {
            let turn = |a: &[f64; 3], b: &[f64; 3], c: P2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            for [a, b, c] in &self.facets {
                let w = [turn(b, c, p), turn(c, a, p), turn(a, b, p)];
                let all = w[0] + w[1] + w[2];
                if w.iter().all(|w| *w >= -1e-9 * all) && all > 0.0 {
                    return (a[2] * w[0] + b[2] * w[1] + c[2] * w[2]) / all;
                }
            }
            return along_ring(&self.ring, &self.corners, p);
        }
        self.level + self.tilt[0] * (p[0] - self.mid[0]) + self.tilt[1] * (p[1] - self.mid[1])
    }
    /// Kazıda şevlerin en altı, dolguda en üstü; duvarın ardında ±[`WALL`].
    fn z(&self, p: P2) -> f64 {
        if inside(&self.ring, p) {
            return self.floor(p);
        }
        let sign = if self.up { 1.0 } else { -1.0 };
        let mut best = WALL;
        // `foot`: şevin başladığı taban noktası
        let mut take = |foot: f64, h: f64| best = best.min(h + sign * foot);
        for (i, e) in self.edges.iter().enumerate() {
            let off = (p[0] - e.a[0]) * e.n[0] + (p[1] - e.a[1]) * e.n[1];
            if off <= 0.0 {
                continue;
            }
            let l = dist(e.a, e.b);
            let t = ((p[0] - e.a[0]) * (e.b[0] - e.a[0]) + (p[1] - e.a[1]) * (e.b[1] - e.a[1])) / (l * l);
            if e.wall() || !(0.0..=1.0).contains(&t) {
                continue;
            }
            let k = e.samples.partition_point(|s| s.0 <= t).clamp(1, e.samples.len() - 1);
            let (a, b) = (&e.samples[k - 1], &e.samples[k]);
            let foot = self.foot(i, t, [e.a[0] + (e.b[0] - e.a[0]) * t, e.a[1] + (e.b[1] - e.a[1]) * t]);
            take(foot, mixed(&a.1, &b.1, (t - a.0) / (b.0 - a.0), off));
        }
        for (i, (c, from, turn, a, b)) in self.fans.iter().enumerate().filter_map(|(i, f)| Some((i, f.as_ref()?))) {
            let d = [p[0] - c[0], p[1] - c[1]];
            let w = (atan2(d[1], d[0]) - from + PI * 1e-9).rem_euclid(TAU);
            if w <= turn + PI * 2e-9 {
                take(self.foot(i, 0.0, *c), mixed(a, b, (w / turn).clamp(0.0, 1.0), hypot(d[0], d[1])));
            }
        }
        sign * best
    }
}

/// Çizgi boyunca kazılan ya da doldurulan şerit: hendek, hat, rampa, yol terasmanı. Çiftler sol ve sağ yandır.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    /// eksen ve taban kotu
    pub path: Vec<[f64; 3]>,
    /// her köşede eksenden sola ve sağa genişlik
    pub half: Vec<[f64; 2]>,
    pub cut: [Shape; 2],
    /// dolgu şevi; yoksa yalnız kazar
    pub fill: Option<[Shape; 2]>,
}
struct Band {
    strip: Strip,
    cut: [Profile; 2],
    fill: Option<[Profile; 2]>,
}
impl From<Strip> for Band {
    fn from(strip: Strip) -> Band {
        let of = |s: &[Shape; 2]| [s[0].profile(), s[1].profile()];
        Band { cut: of(&strip.cut), fill: strip.fill.as_ref().map(of), strip }
    }
}
impl Band {
    /// Kazı ve dolgu yüzeyi.
    fn z(&self, p: P2) -> [f64; 2] {
        let mut out = [f64::INFINITY, f64::NEG_INFINITY];
        let Strip { path, half, .. } = &self.strip;
        let last = path.len().saturating_sub(2);
        let mut best = f64::INFINITY;
        for (i, w) in path.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let l = hypot(b[0] - a[0], b[1] - a[1]);
            if l < 1e-9 {
                continue;
            }
            let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let s = (p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1];
            let across = (p[0] - a[0]) * u[1] - (p[1] - a[1]) * u[0];
            let (off, right) = (across.abs(), usize::from(across > 0.0));
            let t = (s / l).clamp(0.0, 1.0);
            let past = if (i == 0 && s < 0.0) || (i == last && s > l) { (s - s.clamp(0.0, l)).abs() } else { 0.0 };
            let halves = [0, 1].map(|k| half[i][k] + (half[i + 1][k] - half[i][k]) * t);
            // iç köşede en yakın noktaya uzaklık, uçta düz kapanır
            let side = if past > 0.0 || (0.0..=l).contains(&s) { off } else { hypot(off, s - s.clamp(0.0, l)) };
            let d = hypot(past, (side - halves[right]).max(0.0));
            let z = a[2] + (b[2] - a[2]) * t;
            // uçta soldan sağa, iki yanın şevi karışır
            let rise = |of: &[Profile; 2]| {
                if past > 0.0 {
                    mixed(&of[0], &of[1], ((across + halves[0]) / (halves[0] + halves[1]).max(1e-9)).clamp(0.0, 1.0), d)
                } else {
                    along(&of[right], d)
                }
            };
            out[0] = out[0].min(z + rise(&self.cut));
            if let Some(f) = &self.fill {
                // dolguda en yakın parça geçerlidir; komşu parçanın kotu taşmaz
                if d < best {
                    best = d;
                    out[1] = z - rise(f);
                }
            }
        }
        out
    }
    /// Tabanın en dar yeri.
    fn narrow(&self) -> f64 {
        self.strip.half.iter().map(|h| h[0] + h[1]).fold(f64::INFINITY, f64::min)
    }
    /// `p` tabana `by`'dan yakın mı?
    fn near(&self, p: P2, by: f64) -> bool {
        let Strip { path, half, .. } = &self.strip;
        path.windows(2).zip(half.windows(2)).any(|(w, h)| {
            let (a, b) = ([w[0][0], w[0][1]], [w[1][0], w[1][1]]);
            let far = h.iter().flatten().copied().fold(0.0, f64::max) + by;
            let d = [b[0] - a[0], b[1] - a[1]];
            let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-12);
            let t = t.clamp(0.0, 1.0);
            dist(p, [a[0] + d[0] * t, a[1] + d[1] * t]) <= far
        })
    }
    fn bounds(&self) -> impl Iterator<Item = P2> + '_ {
        self.strip.path.iter().zip(&self.strip.half).flat_map(|(p, h)| {
            let h = h[0].max(h[1]);
            [[p[0] - h, p[1] - h], [p[0] + h, p[1] + h]]
        })
    }
    /// Tabanın sınırı, köşelerde açıortayla; keskin köşede kendini keserse boş.
    fn outline(&self) -> Vec<P2> {
        let Strip { path, half, .. } = &self.strip;
        let mut points: Vec<(P2, [f64; 2])> = path.iter().zip(half).map(|(p, h)| ([p[0], p[1]], *h)).collect();
        points.dedup_by(|a, b| dist(a.0, b.0) < 1e-6);
        let n = points.len();
        if n < 2 {
            return vec![];
        }
        let left = |i: usize| {
            let (a, b) = (points[i].0, points[i + 1].0);
            let l = dist(a, b);
            [(a[1] - b[1]) / l, (b[0] - a[0]) / l]
        };
        let edge = |k: usize| {
            let by = |i: usize| {
                let (p, h) = points[i];
                let (u, v) = (left(i.max(1) - 1), left(i.min(n - 2)));
                let c = (1.0 + u[0] * v[0] + u[1] * v[1]).max(0.2);
                let h = if k == 0 { h[0] } else { -h[1] };
                [p[0] + h * (u[0] + v[0]) / c, p[1] + h * (u[1] + v[1]) / c]
            };
            (0..n).map(by).collect::<Vec<_>>()
        };
        ring(&edge(1).into_iter().chain(edge(0).into_iter().rev()).collect::<Vec<_>>()).unwrap_or_default()
    }
}

/// Hesaba hazır alan.
struct Ready {
    bowls: Vec<Bowl>,
    fills: Vec<Bowl>,
    strips: Vec<Band>,
    /// yapının oturduğu yer ve altı: geri dolgu buraya girmez
    structure: Option<(Vec<P2>, f64)>,
}
impl Ready {
    /// Kazı yüzeyi ve dolgu yüzeyi.
    fn z(&self, p: P2) -> [f64; 2] {
        let mut out = [f64::INFINITY, f64::NEG_INFINITY];
        self.bowls.iter().for_each(|b| out[0] = out[0].min(b.z(p)));
        self.fills.iter().for_each(|b| out[1] = out[1].max(b.z(p)));
        for s in &self.strips {
            let z = s.z(p);
            out = [out[0].min(z[0]), out[1].max(z[1])];
        }
        out
    }
}

/// Bir alanın sonucu.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Part {
    /// alanın tek başına, aşamanın başındaki yüzeyden kazısı ve dolgusu
    pub cut: f64,
    pub fill: f64,
    pub base_area: f64,
    pub top_area: f64,
    /// kazı ve dolgu şevlerinin plandaki alanı
    pub slopes: P2,
    /// taban üstünde en az ve en çok derinlik (kazı artı)
    pub depth: P2,
    /// büyütülmüş taban
    pub base: Vec<P2>,
    /// şevin üst (dolguda alt) çizgisi
    pub mouth: Vec<Vec<P2>>,
    /// iksalı kenarlar: sıra, boy, alan
    pub shored: Vec<(usize, f64, f64)>,
    /// iksasız ve [`SHORE_FROM`]'dan derin dik kenarlar: sıra, derinlik
    pub steep: Vec<(usize, f64)>,
    pub over: Vec<Over>,
    /// zeminin bilinmediği yere taşıyor
    pub clipped: bool,
}
/// Parsel dışına taşma: parselin kenarı, en büyük uzaklık, taşan yerin iki ucu, sebep olan taban kenarı.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Over {
    pub edge: usize,
    pub distance: f64,
    pub ends: [P2; 2],
    pub from: Option<usize>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageResult {
    pub cut: f64,
    pub fill: f64,
    /// alanların tek tek toplamından fazlası: ortak yer
    pub common: f64,
    pub parts: Vec<Part>,
    /// kazı derinliğine göre sınıflar
    pub soils: Vec<f64>,
    /// geri dolguda düşülen yapı ve grobeton
    pub structure: f64,
}
pub struct Dig {
    pub stages: Vec<StageResult>,
    /// zemin ve her aşamanın sonundaki yüzey
    pub ground: Raster,
    pub surfaces: Vec<Raster>,
    ready: Vec<Vec<Ready>>,
    backfill: Vec<bool>,
    fine: Fine,
}

/// Kapalı çizginin kenarlarının dışa bakan dikleri (saat yönünün tersine çizgide).
fn normals(r: &[P2]) -> Vec<P2> {
    let n = r.len();
    (0..n)
        .map(|i| {
            let (a, b) = (r[i], r[(i + 1) % n]);
            let l = dist(a, b);
            [(b[1] - a[1]) / l, (a[0] - b[0]) / l]
        })
        .collect()
}

/// Kuralların okuduğu zemin: başlangıç yüzeyi ve tabakaların üstü (yukarıdan aşağı).
pub struct Earth<'a> {
    pub ground: &'a dyn Fn(P2) -> f64,
    pub tops: Vec<Box<dyn Fn(P2) -> f64 + 'a>>,
}

fn bowl(a: &Area, base: &[P2], level: f64, corners: Vec<f64>, cut: bool, z: &dyn Fn(P2) -> f64, earth: &Earth) -> Bowl {
    let n = base.len();
    let out = normals(base);
    let ruled = !a.rules.is_empty();
    let line = |f: &dyn Fn(P2) -> f64, p: P2, u: P2| -> Vec<P2> {
        let level = if corners.is_empty() { level } else { along_ring(base, &corners, p) };
        // 0'ın biraz gerisinden: ilk nokta tam kenardadır
        let k = 240;
        (-1..=k).map(|i| REACH.min(120.0) * i as f64 / k as f64).map(|d| [d, f([p[0] + u[0] * d, p[1] + u[1] * d]) - level]).collect()
    };
    let profile = |p: P2, u: P2, own: Option<&EdgeSlope>| -> Profile {
        let own_slope = own.and_then(|e| e.slope);
        if own.is_some_and(|e| e.vertical) {
            return plain(0.0, [0.0; 2]);
        }
        if !ruled || own_slope.is_some() {
            let mut shape = a.shape(cut, 0);
            if let Some(e) = own.filter(|e| cut && (e.slope.is_some() || e.bench_height.is_some() || e.bench_width.is_some())) {
                shape.rows.clear();
                shape.slope = e.slope.unwrap_or(shape.slope);
                shape.bench_height = e.bench_height.unwrap_or(shape.bench_height);
                shape.bench_width = e.bench_width.unwrap_or(shape.bench_width);
            } else if let Some(slope) = own_slope {
                shape = Shape::plain(slope);
            }
            return shape.profile();
        }
        let (g, tops) = (line(z, p, u), earth.tops.iter().map(|t| line(t, p, u)).collect::<Vec<_>>());
        let from = read(&g, 0.0, 0.0);
        if from.is_nan() || (from > 0.0) != cut {
            return plain(if cut { a.slope } else { a.fill_slope }, [0.0; 2]);
        }
        let w = walk(&a.rules, Place { cut, side: 0, s: 0.0 }, &g, &tops, [0.0, 0.0], 119.0, 0.0);
        w.path.iter().map(|p| [p[0], p[1].abs()]).collect()
    };
    let edges: Vec<Edge> = (0..n)
        .map(|i| {
            let (p, q) = (base[i], base[(i + 1) % n]);
            let own = a.edges.iter().find(|e| e.edge == i);
            let samples = if own.is_some_and(|e| e.shored) && cut {
                vec![]
            } else {
                let k = if ruled { (dist(p, q) / STEP).ceil().max(1.0) as usize } else { 1 };
                let at = |j: usize| {
                    let t = j as f64 / k as f64;
                    (t, profile([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t], out[i], own))
                };
                (0..=k).map(at).collect()
            };
            Edge { a: p, b: q, n: out[i], samples }
        })
        .collect();
    let fans = (0..n)
        .map(|i| {
            let (e, f) = (&edges[(i + n - 1) % n], &edges[i]);
            let from = atan2(e.n[1], e.n[0]);
            let turn = (atan2(f.n[1], f.n[0]) - from + PI).rem_euclid(TAU) - PI;
            // duvarın köşesinde şev duvarın düzleminde biter
            (turn > 1e-9 && !e.wall() && !f.wall())
                .then(|| (base[i], from, turn, e.samples[e.samples.len() - 1].1.clone(), f.samples[0].1.clone()))
        })
        .collect();
    let area = signed_area(base) * 6.0;
    let mid = [0, 1].map(|k| {
        let o = base[0][k];
        o + (0..n)
            .map(|i| (base[i], base[(i + 1) % n]))
            .map(|(p, q)| (p[k] + q[k] - 2.0 * o) * ((p[0] - base[0][0]) * (q[1] - base[0][1]) - (q[0] - base[0][0]) * (p[1] - base[0][1])))
            .sum::<f64>()
            / area
    });
    let (g, way) = (if a.kind == Kind::Platform { a.drain / 100.0 } else { 0.0 }, a.fall.to_radians());
    let facets = if corners.is_empty() { vec![] } else { facets(base, &corners) };
    Bowl { ring: base.to_vec(), level, corners, facets, mid, tilt: [-g * sin(way), -g * cos(way)], edges, fans, up: cut }
}

impl Area {
    pub fn valid(&self) -> bool {
        let good = |v: f64, hi: f64| (0.0..=hi).contains(&v);
        good(self.lean, 10.0)
            && good(self.drain, 100.0)
            && self.fall.is_finite()
            && good(self.gap, 100.0)
            && good(self.slope, 20.0)
            && good(self.fill_slope, 20.0)
            && good(self.bench_height, 100.0)
            && good(self.bench_width, 100.0)
            && self.edges.iter().all(|e| e.slope.is_none_or(|s| good(s, 20.0)))
            && [&self.cut_shape, &self.fill_shape, &self.right.cut, &self.right.fill].into_iter().flatten().all(Shape::valid)
            && self.widths.is_none_or(|w| w.iter().all(|w| good(*w, 1000.0)) && w[0] + w[1] > 0.0)
            && self.ramps.iter().all(|r| r.width > 0.0 && r.grade > 0.0 && r.turn.is_finite() && good(r.at, 1.0))
    }
    /// Kazı ya da dolgu şevi; `side` 1 hattın sağ yanı.
    pub fn shape(&self, cut: bool, side: usize) -> Shape {
        let (own, right) = if cut { (&self.cut_shape, &self.right.cut) } else { (&self.fill_shape, &self.right.fill) };
        right.as_ref().filter(|_| side == 1).or(own.as_ref()).cloned().unwrap_or_else(|| {
            if cut {
                Shape { slope: self.slope, bench_height: self.bench_height, bench_width: self.bench_width, ..Default::default() }
            } else {
                Shape::plain(self.fill_slope)
            }
        })
    }
    /// Köşelerin (`ring`) kotu; köşe kotu verilmemişse boş.
    fn corners(&self) -> Option<Vec<f64>> {
        filled(&self.ring, true, &self.levels).filter(|_| !self.kind.runs())
    }
    /// Alanın sınırında ya da hattın ekseninde `p`'nin proje kotu (grobetonsuz).
    pub fn level_at(&self, p: P2) -> f64 {
        if self.kind.runs() {
            let path = self.axis();
            let near = |q: &&[f64; 3]| dist([q[0], q[1]], p);
            return path.iter().min_by(|a, b| near(a).total_cmp(&near(b))).map_or(f64::NAN, |q| q[2]);
        }
        self.corners().map_or(self.level.unwrap_or(f64::NAN), |z| along_ring(&self.ring, &z, p))
    }
    /// Hattın ekseni, köşe kotlarıyla.
    pub fn axis(&self) -> Vec<[f64; 3]> {
        let flat: Vec<P2> = self.path.iter().map(|p| [p[0], p[1]]).collect();
        let own = filled(&flat, false, &self.levels);
        let z = |i: usize| match &own {
            Some(z) => z[i],
            // hattın köşe kotu verilmeden zemini bilinmez; hendekte çizginin kendi kotu da taban kotudur
            None if self.kind == Kind::Line => self.level.unwrap_or(f64::NAN),
            None if self.path[i][2].is_nan() => self.level.unwrap_or(f64::NAN),
            None => self.path[i][2],
        };
        self.path.iter().enumerate().map(|(i, p)| [p[0], p[1], z(i)]).collect()
    }
    /// Proje kotlarının hepsini `by` kadar kaydırır.
    pub fn raise(&mut self, by: f64) {
        self.level = self.level.map(|z| z + by);
        self.levels.iter_mut().flatten().for_each(|z| *z += by);
        self.path.iter_mut().for_each(|p| p[2] += by);
    }
    /// Büyütülmüş taban, alt kotu ve köşelerinin kotları.
    fn base(&self) -> Result<(Vec<P2>, f64, Vec<f64>), Fault> {
        let gap = if self.kind == Kind::Foundation { self.gap } else { 0.0 };
        let base = grow(&self.ring, gap).ok_or(Fault::Shape)?;
        if let Some(z) = self.corners() {
            let corners: Vec<f64> = base.iter().map(|p| along_ring(&self.ring, &z, *p) - self.lean).collect();
            return Ok((base, corners.iter().sum::<f64>() / corners.len() as f64, corners));
        }
        let level = self.level.filter(|z| z.is_finite()).ok_or(Fault::Invalid)?;
        Ok((base, level - self.lean, vec![]))
    }
    fn ready(&self, z: &dyn Fn(P2) -> f64, earth: &Earth) -> Result<Ready, Fault> {
        if !self.valid() {
            return Err(Fault::Invalid);
        }
        let mut out = Ready { bowls: vec![], fills: vec![], strips: vec![], structure: None };
        if self.kind.runs() {
            let path: Vec<[f64; 3]> = self.axis().iter().map(|p| [p[0], p[1], p[2] - self.lean]).collect();
            let half = self.widths.unwrap_or([self.width / 2.0; 2]).map(|w| w + self.gap);
            if path.len() < 2
                || !path.iter().flatten().all(|v| v.is_finite())
                || !(half[0] + half[1]).is_finite()
                || half[0] + half[1] <= 0.0
            {
                return Err(Fault::Invalid);
            }
            let sides = |cut: bool| [self.shape(cut, 0), self.shape(cut, 1)];
            let fill = self.kind.fills().then(|| sides(false));
            out.strips.push(Strip { half: vec![half; path.len()], path, cut: sides(true), fill }.into());
            return Ok(out);
        }
        let (base, level, corners) = self.base()?;
        out.bowls.push(bowl(self, &base, level, corners.clone(), true, z, earth));
        for s in &self.steps {
            let part = Area { edges: vec![], ..self.clone() };
            let ring = grow(&s.ring, if self.kind == Kind::Foundation { self.gap } else { 0.0 }).ok_or(Fault::Shape)?;
            out.bowls.push(bowl(&part, &ring, s.level.ok_or(Fault::Invalid)? - self.lean, vec![], true, z, earth));
        }
        if self.kind == Kind::Platform {
            out.fills.push(bowl(self, &base, level, corners.clone(), false, z, earth));
        } else {
            out.structure = Some((ring(&self.ring).ok_or(Fault::Shape)?, level));
        }
        for r in &self.ramps {
            let (a, b) = (base[r.edge % base.len()], base[(r.edge + 1) % base.len()]);
            let l = dist(a, b);
            let (n, turn) = ([(b[1] - a[1]) / l, (a[0] - b[0]) / l], r.turn.to_radians());
            let u = [n[0] * cos(turn) - n[1] * sin(turn), n[0] * sin(turn) + n[1] * cos(turn)];
            let from = [a[0] + (b[0] - a[0]) * r.at, a[1] + (b[1] - a[1]) * r.at];
            // zemine varana dek; başı tabanın içinde kalır
            let far = REACH;
            let e = r.edge % base.len();
            let level = if corners.is_empty() { level } else { corners[e] + (corners[(e + 1) % base.len()] - corners[e]) * r.at };
            let path = vec![[from[0], from[1], level], [from[0] + u[0] * far, from[1] + u[1] * far, level + far * r.grade / 100.0]];
            let cut = [Shape::plain(self.shape(true, 0).slope), Shape::plain(self.shape(true, 0).slope)];
            out.strips.push(Strip { path, half: vec![[r.width / 2.0; 2]; 2], cut, fill: None }.into());
        }
        Ok(out)
    }
}

/// Aşamaları sırayla kurar. `strips[i]`: `i`. aşamaya giren yol terasmanları; `soils`: kazının derinlik sınıflarının altları (m).
/// `cells`: sürüklerken kaba ağ. Hata, aşamanın ve alanın sırasıyla döner.
pub fn solve(
    earth: &Earth,
    stages: &[Stage],
    strips: &[Vec<Strip>],
    parcel: Option<&[P2]>,
    soils: &[f64],
    cells: Option<f64>,
) -> Result<Dig, (usize, usize, Fault)> {
    let ground = earth.ground;
    let mut ready: Vec<Vec<Ready>> = vec![];
    let backfill: Vec<bool> = stages.iter().map(|s| s.backfill).collect();
    for (i, s) in stages.iter().enumerate() {
        let mut list = vec![];
        for (k, a) in s.areas.iter().enumerate().filter(|_| !s.backfill) {
            let z = |p: P2| level(&ready, &backfill, ground, p);
            list.push(a.ready(&z, earth).map_err(|f| (i, k, f))?);
        }
        for t in strips.get(i).into_iter().flatten().filter(|t| !s.backfill && t.path.len() > 1) {
            list.push(Ready { bowls: vec![], fills: vec![], strips: vec![t.clone().into()], structure: None });
        }
        ready.push(list);
    }
    let all = ready.iter().flatten();
    let points: Vec<P2> = all
        .flat_map(|r| {
            let rings = r.bowls.iter().chain(&r.fills).flat_map(|b| b.ring.iter().copied());
            // rampanın ucu zeminin üstünde kalır; kutuyu tabanı belirler
            let ends = r.strips.iter().filter(|_| r.bowls.is_empty()).flat_map(|s| s.bounds());
            rings.chain(ends).collect::<Vec<_>>()
        })
        .collect();
    if points.is_empty() {
        return Err((0, 0, Fault::Shape));
    }
    let change = |p: P2| {
        let g = ground(p);
        let mut z = g;
        let mut sum = if g.is_nan() { f64::NAN } else { 0.0 };
        for (list, _) in ready.iter().zip(&backfill).filter(|b| !b.1) {
            let next = after(list, z, p);
            sum += (next - z).abs();
            z = next;
        }
        sum
    };
    let r = Raster::settle(box_of(&points), FINE, cells.unwrap_or(CELLS), change, |v| v > 1e-9).ok_or((0, 0, Fault::Open))?;
    let one = r.cell * r.cell;
    let base = r.map(|k| ground(r.center(k)));
    if base.v.iter().all(|z| z.is_nan()) {
        return Err((0, 0, Fault::Ground));
    }
    let parcel = parcel.and_then(ring);
    let fine = if cells.is_some() { Fine { split: 1 } } else { Fine::new(&ready, r.cell) };
    let mut out =
        Dig { stages: vec![], ground: base, surfaces: vec![], ready: vec![], backfill: backfill.clone(), fine: Fine { split: 1 } };
    for (i, list) in ready.iter().enumerate() {
        let before = if i == 0 { out.ground.clone() } else { out.surfaces[i - 1].clone() };
        let mut stage = StageResult { soils: vec![0.0; soils.len() + usize::from(!soils.is_empty())], ..Default::default() };
        if backfill[i] {
            let first = opened(&backfill, i);
            let to = if first == 0 { out.ground.clone() } else { out.surfaces[first - 1].clone() };
            let holes: Vec<&(Vec<P2>, f64)> = ready[first..i].iter().flatten().filter_map(|r| r.structure.as_ref()).collect();
            let mut whole = 0.0;
            for k in 0..r.v.len() {
                let d = to.v[k] - before.v[k];
                if d > 0.0 {
                    whole += d * one;
                }
            }
            // yapı: oturduğu alan × önceki yüzeye kadarki ortalama yükseklik
            for (ring, bottom) in holes {
                let (mut n, mut h) = (0.0, 0.0);
                for k in (0..r.v.len()).filter(|k| inside(ring, r.center(*k)) && !to.v[*k].is_nan()) {
                    (n, h) = (n + 1.0, h + (to.v[k] - bottom).max(0.0));
                }
                if n > 0.0 {
                    stage.structure += signed_area(ring) * h / n;
                }
            }
            stage.fill = (whole - stage.structure).max(0.0);
            out.surfaces.push(Raster { v: before.v.iter().zip(&to.v).map(|(a, b)| a.max(*b)).collect(), ..r.clone() });
            out.stages.push(stage);
            continue;
        }
        let areas = &stages[i].areas;
        for (k, item) in list.iter().enumerate() {
            let was = |p: P2| level(&ready[..i], &backfill, ground, p);
            stage.parts.push(part(item, areas.get(k), &before, &was, &r, &fine, parcel.as_deref()));
        }
        let next = r.map(|k| after(list, before.v[k], r.center(k)));
        fine.each(
            &r,
            &list.iter().collect::<Vec<_>>(),
            |k| before.v[k] != next.v[k],
            |p, k, one| {
                let (g, z, new) = match k {
                    Some(k) => (out.ground.v[k], before.v[k], next.v[k]),
                    None => {
                        let z = level(&ready[..i], &backfill, ground, p);
                        (ground(p), z, after(list, z, p))
                    }
                };
                let d = z - new;
                if d > 0.0 {
                    stage.cut += d * one;
                    let deep = g - z;
                    // doğal zeminin üstündeki dolgu ilk sınıftandır
                    let mut from = f64::NEG_INFINITY;
                    for (v, to) in stage.soils.iter_mut().zip(soils.iter().copied().chain([f64::INFINITY])) {
                        // sınıf, doğal zeminden derinliğe göredir
                        *v += ((deep + d).min(to) - deep.max(from)).max(0.0) * one;
                        from = to;
                    }
                } else if d < 0.0 {
                    stage.fill -= d * one;
                }
            },
        );
        stage.common = stage.parts.iter().map(|p| p.cut).sum::<f64>() - stage.cut;
        out.surfaces.push(next);
        out.stages.push(stage);
    }
    (out.ready, out.fine) = (ready, fine);
    Ok(out)
}

/// `i`. geri dolgunun doldurduğu ilk aşama: kendisinden önceki, dolgu yapmayan son temel aşamaları.
fn opened(backfill: &[bool], i: usize) -> usize {
    // önceki geri dolgudan sonraki ilk; hepsi kazıysa son aşama
    let start = backfill[..i].iter().rposition(|b| *b).map_or(0, |k| k + 1);
    start.max(i.saturating_sub(1))
}

/// Hacmin toplandığı yerler. Dar şerit ağın hücresinden az genişse çevresindeki hücreler bölünür: uzun hatta hücre büyüktür,
/// 3 m'lik platform tek hücre ortasıyla ölçülemez.
struct Fine {
    /// hücrenin bir kenarındaki bölüm sayısı; 1 yalnız ortası
    split: usize,
}
impl Fine {
    fn new(ready: &[Vec<Ready>], cell: f64) -> Fine {
        // rampa sayılmaz: ağın hücresini onun indiği taban belirler, zaten sıktır
        let least =
            ready.iter().flatten().filter(|r| r.bowls.is_empty()).flat_map(|r| &r.strips).map(Band::narrow).fold(f64::INFINITY, f64::min);
        Fine { split: ((cell * 160.0 / least).ceil() as usize).clamp(1, 24) }
    }
    /// Her yerin kotu, varsa hücrenin sırası ve alanı.
    fn each(&self, r: &Raster, list: &[&Ready], moved: impl Fn(usize) -> bool, mut f: impl FnMut(P2, Option<usize>, f64)) {
        let one = r.cell * r.cell;
        let m = self.split;
        for k in 0..r.v.len() {
            let c = r.center(k);
            if m == 1 || !(moved(k) || list.iter().filter(|l| l.bowls.is_empty()).flat_map(|l| &l.strips).any(|s| s.near(c, r.cell))) {
                f(c, Some(k), one);
                continue;
            }
            for i in 0..m * m {
                let at = |i: usize| ((i as f64 + 0.5) / m as f64 - 0.5) * r.cell;
                f([c[0] + at(i % m), c[1] + at(i / m)], None, one / (m * m) as f64);
            }
        }
    }
}

fn after(list: &[Ready], z: f64, p: P2) -> f64 {
    let [mut low, mut high] = [f64::INFINITY, f64::NEG_INFINITY];
    for r in list {
        let [c, f] = r.z(p);
        (low, high) = (low.min(c), high.max(f));
    }
    if z.is_nan() {
        return z;
    }
    // kazı dolgudan önceliklidir: temel, platformun dolgusunu da keser
    z.max(high).min(low)
}
fn level(ready: &[Vec<Ready>], backfill: &[bool], ground: &dyn Fn(P2) -> f64, p: P2) -> f64 {
    let g = ground(p);
    let mut z = g;
    let mut trail = vec![];
    for (i, list) in ready.iter().enumerate() {
        trail.push(z);
        z = if backfill[i] { z.max(trail[opened(backfill, i)]) } else { after(list, z, p) };
    }
    z
}
impl Dig {
    /// `p`'de zemin ve her aşamanın sonundaki kot.
    pub fn at(&self, ground: impl Fn(P2) -> f64, p: P2) -> Vec<f64> {
        let mut out = vec![ground(p)];
        for (i, list) in self.ready.iter().enumerate() {
            let z = out[i];
            out.push(if self.backfill[i] { z.max(out[opened(&self.backfill, i)]) } else { after(list, z, p) });
        }
        out
    }
}

fn part(
    item: &Ready,
    area: Option<&Area>,
    before: &Raster,
    was: &dyn Fn(P2) -> f64,
    r: &Raster,
    fine: &Fine,
    parcel: Option<&[P2]>,
) -> Part {
    let list = std::slice::from_ref(item);
    let next = r.map(|k| after(list, before.v[k], r.center(k)));
    let diff = r.map(|k| before.v[k] - next.v[k]);
    let mut out = Part { depth: [f64::INFINITY, f64::NEG_INFINITY], ..Default::default() };
    if let Some(b) = item.strips.first().filter(|_| area.is_some() && item.bowls.is_empty()) {
        out.base = b.outline();
        out.base_area = signed_area(&out.base).abs();
    } else if let Some(b) = item.bowls.first() {
        out.base = b.ring.clone();
    }
    fine.each(
        r,
        &[item],
        |k| diff.v[k].abs() > 0.0,
        |p, k, one| {
            let d = k.map_or_else(
                || {
                    let z = was(p);
                    z - after(list, z, p)
                },
                |k| diff.v[k],
            );
            if d.abs() > 0.0 {
                *(if d > 0.0 { &mut out.cut } else { &mut out.fill }) += d.abs() * one;
                out.top_area += one;
                if d.abs() > 1e-9 && !out.base.is_empty() && !inside(&out.base, p) {
                    out.slopes[usize::from(d < 0.0)] += one;
                }
            }
        },
    );
    let base = item.bowls.first();
    if let Some(b) = base {
        out.base_area = signed_area(&b.ring);
        for k in (0..r.v.len()).filter(|k| inside(&b.ring, r.center(*k))) {
            if before.v[k].is_nan() {
                out.clipped = true;
            } else {
                out.depth = [out.depth[0].min(diff.v[k]), out.depth[1].max(diff.v[k])];
            }
        }
    } else {
        diff.v.iter().filter(|d| !d.is_nan()).for_each(|d| out.depth = [out.depth[0].min(*d), out.depth[1].max(*d)]);
    }
    if out.depth[0] > out.depth[1] {
        out.depth = [0.0; 2];
    }
    let moved = r.map(|k| if diff.v[k].is_nan() { f64::NAN } else { diff.v[k].abs() - 1e-6 });
    out.clipped |= moved.clipped(|v| v > 0.0);
    // sıfır çizgisi kazıda ve dolguda ayrı aranır: aralarındaki geçiş de sınırdır
    let sided = |sign: f64| {
        let z = r.map(|k| {
            let [c, f] = item.z(r.center(k));
            let z = before.v[k];
            if sign > 0.0 {
                z - c.min(z + 5.0)
            } else {
                f.max(z - 5.0) - z
            }
        });
        z.contour(0.0)
    };
    out.mouth = sided(1.0);
    if !item.fills.is_empty() || item.strips.iter().any(|s| s.fill.is_some()) {
        out.mouth.extend(sided(-1.0));
    }
    out.mouth.retain(|l| l.len() > 1);
    if let (Some(b), Some(a)) = (base, area) {
        let raise = |i: usize| {
            // kenarın hemen dışındaki yüzeyden taban kotuna ortalama
            let e = &b.edges[i];
            let n = (dist(e.a, e.b) / 0.5).ceil().max(1.0) as usize;
            let h = (0..n).filter_map(|j| {
                let t = (j as f64 + 0.5) / n as f64;
                let p = [e.a[0] + (e.b[0] - e.a[0]) * t + e.n[0] * 0.01, e.a[1] + (e.b[1] - e.a[1]) * t + e.n[1] * 0.01];
                read_at(before, p).map(|z| (z - b.foot(i, t, p)).max(0.0))
            });
            let v: Vec<f64> = h.collect();
            if v.is_empty() {
                (0.0, 0.0)
            } else {
                (v.iter().sum::<f64>() / v.len() as f64, v.iter().copied().fold(0.0, f64::max))
            }
        };
        for (i, side) in b.edges.iter().enumerate() {
            let own = a.edges.iter().find(|e| e.edge == i);
            let l = dist(side.a, side.b);
            if own.is_some_and(|e| e.shored) {
                out.shored.push((i, l, l * raise(i).0));
            } else if (own.is_some_and(|e| e.vertical || e.slope == Some(0.0))
                || (a.shape(true, 0).profile().get(1).is_some_and(|p| p[0] == 0.0) && a.rules.is_empty()))
                && raise(i).1 > SHORE_FROM
            {
                out.steep.push((i, raise(i).1));
            }
        }
    }
    if let Some(parcel) = parcel {
        out.over = over(&out.mouth, parcel, base);
    }
    out
}
fn read_at(r: &Raster, p: P2) -> Option<f64> {
    let i = [0, 1].map(|k| ((p[k] - r.origin[k]) / r.cell).floor());
    (i[0] >= 0.0 && i[1] >= 0.0 && (i[0] as usize) < r.nx && (i[1] as usize) < r.ny)
        .then(|| r.v[i[1] as usize * r.nx + i[0] as usize])
        .filter(|z| !z.is_nan())
}
fn over(mouth: &[Vec<P2>], parcel: &[P2], base: Option<&Bowl>) -> Vec<Over> {
    let mut far: Vec<Option<(f64, P2, P2, P2)>> = vec![None; parcel.len()];
    // seyrek köşeler arasındaki taşma da görülsün
    for w in mouth.iter().flat_map(|l| l.windows(2)) {
        let n = (dist(w[0], w[1]) / 0.25).ceil().clamp(1.0, 4000.0) as usize;
        for j in 0..=n {
            let t = j as f64 / n as f64;
            let p = [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t];
            if inside(parcel, p) {
                continue;
            }
            let (q, i) = nearest(parcel, p);
            let d = dist(p, q);
            let (a, b) = (parcel[i], parcel[(i + 1) % parcel.len()]);
            let on = |p: P2| (p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1]);
            far[i] = Some(far[i].map_or((d, p, p, p), |f| {
                let worst = if d > f.0 { (d, p) } else { (f.0, f.1) };
                (worst.0, worst.1, if on(p) < on(f.2) { p } else { f.2 }, if on(p) > on(f.3) { p } else { f.3 })
            }));
        }
    }
    // köşenin karşısındaki taşma, dışa bakışı parselin kenarına en yakın olan kenardandır
    let out = normals(parcel);
    let cause = |p: P2, side: usize| {
        let b = base?;
        let far = |e: &Edge| dist(nearest(&[e.a, e.b], p).0, p);
        let least = b.edges.iter().map(far).fold(f64::INFINITY, f64::min);
        let facing = |e: &Edge| e.n[0] * out[side][0] + e.n[1] * out[side][1];
        let on = b.edges.iter().enumerate().filter(|e| far(e.1) < least + 1e-6);
        on.max_by(|a, b| facing(a.1).total_cmp(&facing(b.1))).map(|e| e.0)
    };
    far.iter()
        .enumerate()
        .filter_map(|(edge, f)| f.filter(|f| f.0 > 0.005).map(|f| Over { edge, distance: f.0, ends: [f.2, f.3], from: cause(f.1, edge) }))
        .collect()
}

/// Sahadaki ölçü (`now`) ile zemin ve proje yüzeyi arasında yapılan, kalan ve fazla iş, m³.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Interim {
    pub cut_done: f64,
    pub cut_left: f64,
    /// projeden aşağı kazılan
    pub cut_over: f64,
    pub fill_done: f64,
    pub fill_left: f64,
    /// projeden yukarı doldurulan
    pub fill_over: f64,
    /// karşılaştırılan ve ölçüsü olmayan alan
    pub area: f64,
    pub unknown: f64,
}
impl Dig {
    /// `now`: sahadaki ölçü. `design`: projenin son yüzeyinin yerine geçen kot; verilen, projeninkidir.
    pub fn interim(&self, ground: impl Fn(P2) -> f64, now: impl Fn(P2) -> f64, design: impl Fn(P2, f64) -> f64) -> Interim {
        let mut o = Interim::default();
        let Some(last) = self.surfaces.last() else { return o };
        let list: Vec<&Ready> = self.ready.iter().flatten().collect();
        self.fine.each(
            &self.ground,
            &list,
            |k| self.ground.v[k] != last.v[k],
            |p, k, one| {
                let (g, z) = match k {
                    Some(k) => (self.ground.v[k], last.v[k]),
                    None => (ground(p), self.at(&ground, p)[self.surfaces.len()]),
                };
                let z = design(p, z);
                if (g + z).is_nan() || (g - z).abs() < 1e-9 {
                    return;
                }
                let m = now(p);
                if m.is_nan() {
                    o.unknown += one;
                    return;
                }
                o.area += one;
                if z < g {
                    // projeye kadar inen kısım yapılan, altı fazla
                    o.cut_done += (g - m.max(z)).max(0.0) * one;
                    o.cut_left += (m.min(g) - z).max(0.0) * one;
                    o.cut_over += (z - m).max(0.0) * one;
                } else {
                    o.fill_done += (m.min(z) - g).max(0.0) * one;
                    o.fill_left += (z - m.max(g)).max(0.0) * one;
                    o.fill_over += (m - z).max(0.0) * one;
                }
            },
        );
        o
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(a: f64, b: f64) -> Vec<P2> {
        vec![[a, a], [b, a], [b, b], [a, b]]
    }
    fn earth(z: &dyn Fn(P2) -> f64) -> Earth<'_> {
        Earth { ground: z, tops: vec![] }
    }
    fn one(area: Area, z: f64) -> StageResult {
        let g = move |_: P2| z;
        let mut d = solve(&earth(&g), &[Stage { areas: vec![area], ..Default::default() }], &[], None, &[], None).unwrap();
        d.stages.remove(0)
    }
    fn near(a: f64, b: f64, by: f64) {
        assert!((a - b).abs() <= by * b.abs().max(1e-9), "{a} beklenen {b}");
    }
    fn pit(slope: f64) -> Area {
        Area { ring: square(0.0, 20.0), level: Some(-4.0), slope, ..Default::default() }
    }

    /// 20×20 taban, 4 m, 1:1: prizma + yanlar + koniler.
    #[test]
    fn closed_forms() {
        let v = 1600.0 + 80.0 * 4.0 * 4.0 / 2.0 + PI * 16.0 * 4.0 / 3.0;
        near(one(pit(1.0), 0.0).cut, v, 2e-3);
        // iki palye: her 1,5 m'de 1 m; h yüksekliğinde uzaklık h + kat
        let r = one(Area { bench_height: 1.5, bench_width: 1.0, ..pit(1.0) }, 0.0);
        let area = |x: f64| 400.0 + 80.0 * x + PI * x * x;
        let n = 4000;
        let want: f64 = (0..n).map(|i| (i as f64 + 0.5) / n as f64 * 4.0).map(|h| area(h + (h / 1.5).floor()) * 4.0 / n as f64).sum();
        near(r.cut, want, 2e-3);
        // bir kenar iksalı dik: o yandaki üçgen prizma ve iki çeyrek koni yok
        let shored = EdgeSlope { edge: 1, shored: true, ..Default::default() };
        let r = one(Area { edges: vec![shored], ..pit(1.0) }, 0.0);
        near(r.cut, v - 160.0 - PI * 16.0 * 4.0 / 6.0, 2e-3);
        assert_eq!(r.parts[0].shored.len(), 1);
        near(r.parts[0].shored[0].2, 80.0, 1e-9);
        // bir kenar 2:1: üçgen prizma iki kat, iki köşede uzaklık 1'den 2'ye açıyla doğrusal: ∫(1+t)² = 7/3
        let gentle = EdgeSlope { edge: 1, slope: Some(2.0), ..Default::default() };
        let r = one(Area { edges: vec![gentle], ..pit(1.0) }, 0.0);
        near(r.cut, v + 160.0 + 2.0 * PI * 16.0 * 4.0 / 12.0 * (7.0 / 3.0 - 1.0), 2e-3);
        // iksasız dik kenar uyarılır
        let steep = EdgeSlope { edge: 0, vertical: true, ..Default::default() };
        assert_eq!(one(Area { edges: vec![steep], ..pit(1.0) }, 0.0).parts[0].steep, [(0, 4.0)]);
        assert!(one(Area { level: Some(-1.4), ..pit(0.0) }, 0.0).parts[0].steep.is_empty());
    }

    #[test]
    fn steps_ramps_and_trenches() {
        // kademeli taban: köşedeki 5×5 bir metre daha derin, dik
        let step = Step { ring: vec![[5.0, 5.0], [10.0, 5.0], [10.0, 10.0], [5.0, 10.0]], level: Some(-5.0) };
        near(one(Area { steps: vec![step], ..pit(0.0) }, 0.0).cut, 1625.0, 3e-3);
        // dik çukura %20 rampa, 4 m geniş: 20 m boyunca üçgen
        let ramp = Ramp { edge: 1, at: 0.5, width: 4.0, grade: 20.0, turn: 0.0 };
        near(one(Area { ramps: vec![ramp], ..pit(0.0) }, 0.0).cut, 1600.0 + 4.0 * 20.0 * 4.0 / 2.0, 8e-3);
        // hendek: 1 m taban, 2→3 m derin, 100 m, dik
        let path = vec![[0.0, 0.0, -2.0], [60.0, 0.0, -2.6], [100.0, 0.0, -3.0]];
        near(one(Area { kind: Kind::Trench, path: path.clone(), width: 1.0, slope: 0.0, ..Default::default() }, 0.0).cut, 250.0, 6e-3);
        let r = one(Area { kind: Kind::Trench, path, width: 1.0, slope: 0.5, ..Default::default() }, 0.0);
        // ∫(b·h + m·h²) + uçlar
        let body = 250.0 + 0.5 * (27.0 - 8.0) / 3.0 * 100.0;
        assert!(r.cut > body && r.cut < body * 1.02, "{} {body}", r.cut);
    }

    /// Platform: yarısı kazı yarısı dolgu; sonraki aşama platformdan başlar; geri dolgu yapıyı düşer.
    #[test]
    fn stages_follow_each_other() {
        let g = |p: P2| (p[0] - 10.0) * 0.1;
        let pad =
            Area { kind: Kind::Platform, ring: square(0.0, 20.0), level: Some(0.0), slope: 0.0, fill_slope: 0.0, ..Default::default() };
        let hole = |a: f64, b: f64| Area { ring: square(a, b), level: Some(-2.0), gap: 1.0, slope: 0.0, ..Default::default() };
        let stages = [
            Stage { areas: vec![pad], ..Default::default() },
            Stage { areas: vec![hole(4.0, 8.0), hole(9.0, 13.0)], ..Default::default() },
            Stage { backfill: true, ..Default::default() },
        ];
        let d = solve(&earth(&g), &stages, &[], None, &[1.0], None).unwrap();
        near(d.stages[0].cut, 100.0, 1e-2);
        near(d.stages[0].fill, 100.0, 1e-2);
        // iki 6×6 çukur, x ve y'de 8–9 ortak (1×1)
        near(d.stages[1].cut, 2.0 * 71.0, 1e-2);
        near(d.stages[1].common, 2.0, 5e-2);
        near(d.stages[2].structure, 64.0, 1e-3);
        near(d.stages[2].fill, 142.0 - 64.0, 2e-2);
        // drenaj eğimi: doğuya %10 alçalan platform zemine diktir, hacim ∫|0,2·(x−10)|
        let tilted = Area { fall: 90.0, drain: 10.0, ..stages[0].areas[0].clone() };
        let t = solve(&earth(&g), &[Stage { areas: vec![tilted], ..Default::default() }], &[], None, &[], None).unwrap();
        near(t.stages[0].cut, 200.0, 1e-2);
        near(t.stages[0].fill, 200.0, 1e-2);
        // sonda yüzey platformdur
        let z = d.at(g, [6.0, 6.0]);
        assert_eq!(z[1..], [0.0, -2.0, 0.0]);
        // sınıflar toplamı kazıdır
        near(d.stages[1].soils.iter().sum(), d.stages[1].cut, 1e-9);
        // ara alım: 1 m kazılmış, bir yer fazla
        let flat = |_: P2| 0.0;
        let dug = solve(&earth(&flat), &stages[1..2], &[], None, &[], None).unwrap();
        let i = dug.interim(flat, |p| if inside(&square(3.0, 5.0), p) { -2.5 } else { -1.0 }, |_, z| z);
        near(i.cut_over, 0.5 * 4.0, 5e-2);
        near(i.cut_done + i.cut_left, dug.stages[0].cut, 1e-6);
    }

    /// Kurallı şev düz zeminde kapalı formülü verir: kaya 0,5·2, basamak 1, toprak 1·2.
    #[test]
    fn rules_as_on_the_road() {
        let g = |_: P2| 0.0;
        let e = Earth { ground: &g, tops: vec![Box::new(|_| -2.0)] };
        let r = |layer, slope, step| SlopeRule { cut: true, layer: Some(layer), slope, step, ..Default::default() };
        let a = Area { rules: vec![r(1, 0.5, 1.0), r(0, 1.0, 0.0)], ..pit(9.0) };
        let d = solve(&e, &[Stage { areas: vec![a], ..Default::default() }], &[], None, &[], None).unwrap();
        let area = |x: f64| 400.0 + 80.0 * x + PI * x * x;
        let at = |h: f64| if h < 2.0 { h * 0.5 } else { h };
        let n = 4000;
        let want: f64 = (0..n).map(|i| (i as f64 + 0.5) / n as f64 * 4.0).map(|h| area(at(h)) * 4.0 / n as f64).sum();
        near(d.stages[0].cut, want, 3e-3);
    }

    /// Köşe kotlu taban: hacim köşelerin üçgenlerinden, şev kenardaki kottan başlar.
    #[test]
    fn corner_levels() {
        // batı kenarı −2, doğu kenarı −4: düzlem taban, ortalama 3 m; dik
        let z = |l: [f64; 4]| l.map(Some).to_vec();
        let flat = |levels, slope| Area { levels, level: None, slope, ..pit(0.0) };
        near(one(flat(z([-2.0, -4.0, -4.0, -2.0]), 0.0), 0.0).cut, 1200.0, 2e-3);
        // 1:1: gövde + kenarların üçgenleri (∫h²/2) + köşe konilerinin çeyrekleri
        let h = |a: f64, b: f64| 20.0 * (a * a + a * b + b * b) / 3.0 / 2.0;
        let cone = |h: f64| PI * h * h * h / 3.0 / 4.0;
        let want = 1200.0 + 2.0 * h(2.0, 4.0) + h(2.0, 2.0) + h(4.0, 4.0) + 2.0 * (cone(2.0) + cone(4.0));
        near(one(flat(z([-2.0, -4.0, -4.0, -2.0]), 1.0), 0.0).cut, want, 3e-3);
        // saat yönünde çizilmiş aynı alan ve boş bırakılan köşeler
        let r = Area { ring: vec![[0.0, 0.0], [0.0, 20.0], [20.0, 20.0], [20.0, 0.0]], ..flat(z([-2.0, -2.0, -4.0, -4.0]), 1.0) };
        near(one(r, 0.0).cut, want, 3e-3);
        let ring = [[0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [20.0, 20.0], [0.0, 20.0]];
        assert_eq!(filled(&ring, true, &[Some(-2.0), None, Some(-4.0), Some(-4.0), None]).unwrap(), [-2.0, -3.0, -4.0, -4.0, -3.0]);
        assert_eq!(filled(&ring, false, &[None, Some(1.0), None, None, None]).unwrap(), [1.0; 5]);
        assert_eq!(filled(&ring, true, &[None; 5]), None);
        // platform zeminin ±1 m eğiği: zemin düz 0, batı +1 dolgu, doğu −1 kazı
        let pad = Area { kind: Kind::Platform, fill_slope: 0.0, ..flat(z([1.0, -1.0, -1.0, 1.0]), 0.0) };
        let r = one(pad, 0.0);
        near(r.cut, 100.0, 1e-2);
        near(r.fill, 100.0, 1e-2);
    }

    /// Hat: kırmızı kot köşelerde verilir, iki yanın genişliği ve şevi ayrıdır; uçlar koniyle kapanır.
    #[test]
    fn a_line_with_slopes() {
        let line = |a: f64, b: f64| Area {
            kind: Kind::Line,
            path: vec![[0.0, 0.0, 0.0], [100.0, 0.0, 0.0]],
            levels: vec![Some(a), Some(b)],
            widths: Some([3.0, 2.0]),
            slope: 0.0,
            fill_slope: 0.0,
            ..Default::default()
        };
        // dik: 5 m genişlik × üçgen; ortada zemine değer
        let r = one(line(-2.0, 2.0), 0.0);
        near(r.cut, 250.0, 8e-3);
        near(r.fill, 250.0, 8e-3);
        near(r.parts[0].base_area, 500.0, 1e-9);
        // solda 1:1, sağda 1:2 kazı şevi, h = 2: gövde 10, sol 2, sağ 4 m²
        let r = one(Area { slope: 1.0, right: Right { cut: Some(Shape::plain(2.0)), fill: None }, ..line(-2.0, -2.0) }, 0.0);
        let body = 100.0 * (10.0 + 2.0 + 4.0);
        assert!(r.cut > body + 2.0 * 10.0 && r.cut < body + 2.0 * 26.0, "{}", r.cut);
        assert_eq!(r.fill, 0.0);
        // dolguda şevler aşağı iner
        let r = one(Area { fill_slope: 1.0, ..line(2.0, 2.0) }, 0.0);
        near(r.fill, 100.0 * 14.0 + 2.0 * 5.0 * 2.0 + PI * 4.0 * 2.0 / 3.0, 1e-2);
        near(r.parts[0].slopes[1], 2.0 * 200.0 + 20.0 + PI * 4.0, 1e-2);
        // yalnız kazı aynı eksende doldurmaz
        assert_eq!(one(Area { kind: Kind::Trench, ..line(2.0, 2.0) }, 0.0).fill, 0.0);
    }

    /// Bir kilometrelik dar hatta hücre metrelerce olsa da hacim tutar.
    #[test]
    fn a_long_narrow_line() {
        let line = |path: Vec<[f64; 3]>| Area {
            kind: Kind::Line,
            levels: path.iter().map(|p| Some(p[2])).collect(),
            path,
            widths: Some([1.5, 1.5]),
            slope: 0.5,
            ..Default::default()
        };
        // 3 m taban, 2 m derin, 1:0,5: 8 m²; bir uçta yarım koni ve uç prizması
        let ends = 2.0 * (3.0 + PI / 6.0 * 1.0 * 2.0);
        let r = one(line(vec![[0.0, 0.0, -2.0], [600.0, 800.0, -2.0]]), 0.0);
        near(r.cut, 8000.0 + ends, 5e-3);
        // dik açıyla dönen iki kol: köşe ortak
        let r = one(line(vec![[0.0, 0.0, -2.0], [500.0, 0.0, -2.0], [500.0, 500.0, -2.0]]), 0.0);
        near(r.cut, 8000.0 + ends, 6e-3);
        near(r.parts[0].cut, r.cut, 1e-12);
    }

    /// Şev tanımının yükselişi Android'deki `Slope.rise` iledir.
    #[test]
    fn slope_shapes() {
        let at = |s: &Shape, d: f64| along(&s.profile(), d);
        // her 3 m'de 2 m palye, %5 içe: palye dışa doğru 0,1 m alçalır
        let s = Shape { slope: 1.5, bench_height: 3.0, bench_width: 2.0, bench_grade: 5.0, ..Default::default() };
        for (d, h) in [(3.0, 2.0), (4.5, 3.0), (5.5, 2.95), (6.5, 2.9), (11.0, 5.9), (13.0, 5.8)] {
            assert!((at(&s, d) - h).abs() < 1e-9, "{d}: {} {h}", at(&s, d));
        }
        // özel: 1:0,5 2 m, 1 m düz palye, sonra 1:2 zemine kadar
        let row = |slope, height, width| Row { slope, height, width, grade: 0.0 };
        let s = Shape { rows: vec![row(0.5, 2.0, 0.0), row(0.0, 0.0, 1.0), row(2.0, 9.0, 0.0)], ..Default::default() };
        for (d, h) in [(1.0, 2.0), (2.0, 2.0), (4.0, 3.0), (42.0, 22.0)] {
            assert!((at(&s, d) - h).abs() < 1e-9, "{d}: {} {h}", at(&s, d));
        }
        // satırlarla yazılan tek oran, tek oranla aynıdır; yalnız palye satırı şev değildir
        let r = one(Area { cut_shape: Some(Shape { rows: vec![row(1.0, 0.0, 0.0)], ..Default::default() }), ..pit(9.0) }, 0.0);
        near(r.cut, one(pit(1.0), 0.0).cut, 1e-12);
        assert!(!Shape { rows: vec![row(0.0, 0.0, 1.0)], ..Default::default() }.valid());
        // dolguda palye: 4 m dolgu, her 2 m'de 1 m
        let shape = Shape { slope: 1.0, bench_height: 2.0, bench_width: 1.0, ..Default::default() };
        let pad = Area { kind: Kind::Platform, level: Some(4.0), fill_shape: Some(shape), ..pit(1.0) };
        let area = |x: f64| 400.0 + 80.0 * x + PI * x * x;
        let n = 4000;
        let want: f64 = (0..n).map(|i| (i as f64 + 0.5) / n as f64 * 4.0).map(|h| area(h + (h / 2.0).floor()) * 4.0 / n as f64).sum();
        near(one(pad, 0.0).fill, want, 3e-3);
    }

    #[test]
    fn past_the_parcel() {
        let g = |_: P2| 0.0;
        let parcel = [[-5.0, -5.0], [23.0, -5.0], [23.0, 25.0], [-5.0, 25.0]];
        let d = solve(&earth(&g), &[Stage { areas: vec![pit(1.0)], ..Default::default() }], &[], Some(&parcel), &[], None).unwrap();
        let o = &d.stages[0].parts[0].over;
        assert_eq!((o.len(), o[0].edge, o[0].from), (1, 1, Some(1)));
        near(o[0].distance, 1.0, 1e-2);
        assert!(matches!(
            solve(&earth(&g), &[Stage { areas: vec![Area { level: None, ..pit(1.0) }], ..Default::default() }], &[], None, &[], None),
            Err((0, 0, Fault::Invalid))
        ));
    }
}
