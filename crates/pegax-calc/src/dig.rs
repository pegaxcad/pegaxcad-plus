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
    /// çizgi boyunca; köşe kotları taban kotudur
    Trench,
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
        }
    }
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
    edges: Vec<Edge>,
    /// köşenin yelpazesi: köşe, iki dikin açısı ve dönüş; iki yanın şevi
    fans: Vec<Option<Fan>>,
    up: bool,
}
impl Bowl {
    fn floor(&self, p: P2) -> f64 {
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
        let mut take = |foot: P2, h: f64| best = best.min(h + sign * self.floor(foot));
        for e in &self.edges {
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
            take([e.a[0] + (e.b[0] - e.a[0]) * t, e.a[1] + (e.b[1] - e.a[1]) * t], mixed(&a.1, &b.1, (t - a.0) / (b.0 - a.0), off));
        }
        for (c, from, turn, a, b) in self.fans.iter().flatten() {
            let d = [p[0] - c[0], p[1] - c[1]];
            let w = (atan2(d[1], d[0]) - from + PI * 1e-9).rem_euclid(TAU);
            if w <= turn + PI * 2e-9 {
                take(*c, mixed(a, b, (w / turn).clamp(0.0, 1.0), hypot(d[0], d[1])));
            }
        }
        sign * best
    }
}

/// Çizgi boyunca kazılan ya da doldurulan şerit: hendek, rampa, yol terasmanı.
#[derive(Clone, Debug, PartialEq)]
pub struct Strip {
    /// eksen ve taban kotu
    pub path: Vec<[f64; 3]>,
    /// her köşede yarı genişlik
    pub half: Vec<f64>,
    pub cut: f64,
    pub bench: P2,
    /// dolgu şevi; yoksa yalnız kazar
    pub fill: Option<f64>,
}
impl Strip {
    /// Kazı ve dolgu yüzeyi.
    fn z(&self, p: P2, up: &Profile) -> [f64; 2] {
        let mut out = [f64::INFINITY, f64::NEG_INFINITY];
        let last = self.path.len().saturating_sub(2);
        let mut best = f64::INFINITY;
        for (i, w) in self.path.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            let l = hypot(b[0] - a[0], b[1] - a[1]);
            if l < 1e-9 {
                continue;
            }
            let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
            let s = (p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1];
            let off = ((p[0] - a[0]) * u[1] - (p[1] - a[1]) * u[0]).abs();
            let t = (s / l).clamp(0.0, 1.0);
            let past = if (i == 0 && s < 0.0) || (i == last && s > l) { (s - s.clamp(0.0, l)).abs() } else { 0.0 };
            let half = self.half[i] + (self.half[i + 1] - self.half[i]) * t;
            // iç köşede en yakın noktaya uzaklık, uçta düz kapanır
            let side = if past > 0.0 || (0.0..=l).contains(&s) { off } else { hypot(off, s - s.clamp(0.0, l)) };
            let d = hypot(past, (side - half).max(0.0));
            let z = a[2] + (b[2] - a[2]) * t;
            out[0] = out[0].min(z + along(up, d));
            if let Some(f) = self.fill {
                // dolguda en yakın parça geçerlidir; komşu parçanın kotu taşmaz
                if d < best {
                    best = d;
                    out[1] = z - if f > 0.0 {
                        d / f
                    } else if d > 0.0 {
                        WALL
                    } else {
                        0.0
                    };
                }
            }
        }
        out
    }
    fn bounds(&self) -> impl Iterator<Item = P2> + '_ {
        self.path.iter().zip(&self.half).flat_map(|(p, h)| [[p[0] - h, p[1] - h], [p[0] + h, p[1] + h]])
    }
}

/// Hesaba hazır alan.
struct Ready {
    bowls: Vec<Bowl>,
    fills: Vec<Bowl>,
    strips: Vec<(Strip, Profile)>,
    /// yapının oturduğu yer ve altı: geri dolgu buraya girmez
    structure: Option<(Vec<P2>, f64)>,
}
impl Ready {
    /// Kazı yüzeyi ve dolgu yüzeyi.
    fn z(&self, p: P2) -> [f64; 2] {
        let mut out = [f64::INFINITY, f64::NEG_INFINITY];
        self.bowls.iter().for_each(|b| out[0] = out[0].min(b.z(p)));
        self.fills.iter().for_each(|b| out[1] = out[1].max(b.z(p)));
        for (s, up) in &self.strips {
            let z = s.z(p, up);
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

fn bowl(a: &Area, base: &[P2], level: f64, cut: bool, z: &dyn Fn(P2) -> f64, earth: &Earth) -> Bowl {
    let n = base.len();
    let out = normals(base);
    let ruled = !a.rules.is_empty();
    let line = |f: &dyn Fn(P2) -> f64, p: P2, u: P2| -> Vec<P2> {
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
            let slope = own_slope.unwrap_or(if cut { a.slope } else { a.fill_slope });
            let bench = if cut {
                [own.and_then(|e| e.bench_height).unwrap_or(a.bench_height), own.and_then(|e| e.bench_width).unwrap_or(a.bench_width)]
            } else {
                [0.0; 2]
            };
            return plain(slope, bench);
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
    Bowl { ring: base.to_vec(), level, mid, tilt: [-g * sin(way), -g * cos(way)], edges, fans, up: cut }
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
            && self.ramps.iter().all(|r| r.width > 0.0 && r.grade > 0.0 && r.turn.is_finite() && good(r.at, 1.0))
    }
    /// Büyütülmüş taban ve alt kotu.
    fn base(&self) -> Result<(Vec<P2>, f64), Fault> {
        let level = self.level.filter(|z| z.is_finite()).ok_or(Fault::Invalid)?;
        let gap = if self.kind == Kind::Foundation { self.gap } else { 0.0 };
        Ok((grow(&self.ring, gap).ok_or(Fault::Shape)?, level - self.lean))
    }
    fn ready(&self, z: &dyn Fn(P2) -> f64, earth: &Earth) -> Result<Ready, Fault> {
        if !self.valid() {
            return Err(Fault::Invalid);
        }
        let mut out = Ready { bowls: vec![], fills: vec![], strips: vec![], structure: None };
        let bench = [self.bench_height, self.bench_width];
        if self.kind == Kind::Trench {
            let path: Vec<[f64; 3]> = self
                .path
                .iter()
                .map(|p| [p[0], p[1], if p[2].is_nan() { self.level.unwrap_or(f64::NAN) } else { p[2] } - self.lean])
                .collect();
            if path.len() < 2 || !path.iter().flatten().all(|v| v.is_finite()) || self.width.is_nan() || self.width <= 0.0 {
                return Err(Fault::Invalid);
            }
            let half = vec![self.width / 2.0 + self.gap; path.len()];
            out.strips.push((Strip { path, half, cut: self.slope, bench, fill: None }, plain(self.slope, bench)));
            return Ok(out);
        }
        let (base, level) = self.base()?;
        out.bowls.push(bowl(self, &base, level, true, z, earth));
        for s in &self.steps {
            let part = Area { edges: vec![], ..self.clone() };
            let ring = grow(&s.ring, if self.kind == Kind::Foundation { self.gap } else { 0.0 }).ok_or(Fault::Shape)?;
            out.bowls.push(bowl(&part, &ring, s.level.ok_or(Fault::Invalid)? - self.lean, true, z, earth));
        }
        if self.kind == Kind::Platform {
            out.fills.push(bowl(self, &base, level, false, z, earth));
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
            let path = vec![[from[0], from[1], level], [from[0] + u[0] * far, from[1] + u[1] * far, level + far * r.grade / 100.0]];
            out.strips.push((
                Strip { path, half: vec![r.width / 2.0; 2], cut: self.slope, bench: [0.0; 2], fill: None },
                plain(self.slope, [0.0; 2]),
            ));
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
            list.push(Ready { bowls: vec![], fills: vec![], strips: vec![(t.clone(), plain(t.cut, t.bench))], structure: None });
        }
        ready.push(list);
    }
    let all = ready.iter().flatten();
    let points: Vec<P2> = all
        .flat_map(|r| {
            let rings = r.bowls.iter().chain(&r.fills).flat_map(|b| b.ring.iter().copied());
            // rampanın ucu zeminin üstünde kalır; kutuyu tabanı belirler
            let ends = r.strips.iter().filter(|_| r.bowls.is_empty()).flat_map(|s| s.0.bounds());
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
    let mut out = Dig { stages: vec![], ground: base, surfaces: vec![], ready: vec![], backfill: backfill.clone() };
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
            stage.parts.push(part(item, areas.get(k), &before, &r, parcel.as_deref()));
        }
        let next = r.map(|k| after(list, before.v[k], r.center(k)));
        for k in 0..r.v.len() {
            let d = before.v[k] - next.v[k];
            if d > 0.0 {
                stage.cut += d * one;
                let deep = out.ground.v[k] - before.v[k];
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
        }
        stage.common = stage.parts.iter().map(|p| p.cut).sum::<f64>() - stage.cut;
        out.surfaces.push(next);
        out.stages.push(stage);
    }
    out.ready = ready;
    Ok(out)
}

/// `i`. geri dolgunun doldurduğu ilk aşama: kendisinden önceki, dolgu yapmayan son temel aşamaları.
fn opened(backfill: &[bool], i: usize) -> usize {
    // önceki geri dolgudan sonraki ilk; hepsi kazıysa son aşama
    let start = backfill[..i].iter().rposition(|b| *b).map_or(0, |k| k + 1);
    start.max(i.saturating_sub(1))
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

fn part(item: &Ready, area: Option<&Area>, before: &Raster, r: &Raster, parcel: Option<&[P2]>) -> Part {
    let one = r.cell * r.cell;
    let list = std::slice::from_ref(item);
    let next = r.map(|k| after(list, before.v[k], r.center(k)));
    let diff = r.map(|k| before.v[k] - next.v[k]);
    let mut out = Part { depth: [f64::INFINITY, f64::NEG_INFINITY], ..Default::default() };
    for d in diff.v.iter().filter(|d| d.abs() > 0.0) {
        *(if *d > 0.0 { &mut out.cut } else { &mut out.fill }) += d.abs() * one;
        out.top_area += one;
    }
    let base = item.bowls.first();
    if let Some(b) = base {
        out.base = b.ring.clone();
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
    if !item.fills.is_empty() || item.strips.iter().any(|s| s.0.fill.is_some()) {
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
                read_at(before, p).map(|z| (z - b.level).max(0.0))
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
            } else if (own.is_some_and(|e| e.vertical || e.slope == Some(0.0)) || (a.slope == 0.0 && a.rules.is_empty()))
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
pub fn interim(ground: &Raster, project: &Raster, now: impl Fn(P2) -> f64) -> Interim {
    let one = ground.cell * ground.cell;
    let mut o = Interim::default();
    for k in 0..ground.v.len() {
        let (g, p) = (ground.v[k], project.v[k]);
        if (g + p).is_nan() || (g - p).abs() < 1e-9 {
            continue;
        }
        let m = now(ground.center(k));
        if m.is_nan() {
            o.unknown += one;
            continue;
        }
        o.area += one;
        if p < g {
            // projeye kadar inen kısım yapılan, altı fazla
            o.cut_done += (g - m.max(p)).max(0.0) * one;
            o.cut_left += (m.min(g) - p).max(0.0) * one;
            o.cut_over += (p - m).max(0.0) * one;
        } else {
            o.fill_done += (m.min(p) - g).max(0.0) * one;
            o.fill_left += (p - m.max(g)).max(0.0) * one;
            o.fill_over += (m - p).max(0.0) * one;
        }
    }
    o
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
        let i = interim(&d.surfaces[0], &d.surfaces[1], |p| if inside(&square(3.0, 5.0), p) { -2.5 } else { -1.0 });
        near(i.cut_over, 0.5 * 4.0, 5e-2);
        near(i.cut_done + i.cut_left, d.stages[1].cut, 1e-6);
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
