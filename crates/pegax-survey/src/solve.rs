//! Ölçü defterinin hesabı: indirgeme, yaklaşık koordinatlar, ağın birlikte dengelenmesi, detay noktaları ve kotlar.

use crate::book::{Angle, Book};
use crate::net::{self, Fault, Obs, Rise, Seen};
use crate::transform::{self, Common};
use crate::{azimuth, distance, lsq, mean_angle, wrap, EARTH, GON, P2};
use pegax_geom::math::{cos, sin, tan};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::{PI, TAU};

/// Bir santigrad saniyesi (cc), rad.
pub const CC: f64 = GON / 1e4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// ölçü defterinin metni
    pub book: String,
    pub angle: Angle,
    /// doğrultunun standart sapması, cc
    pub direction: f64,
    /// uzaklığın standart sapması: mm + ppm
    pub distance: f64,
    pub distance_ppm: f64,
    /// aletin ve işaretin merkezlendirilmesi, mm
    pub centering: f64,
    /// kırılma katsayısı
    pub refraction: f64,
    /// uzaklıkların izdüşüm düzlemine indirgenmesi, ppm
    pub scale: f64,
    /// poligon geçkisi: noktalar başlangıçtan sona
    pub route: String,
    /// başlangıçta ve sonda bakılan bilinen noktalar
    pub back: String,
    pub ahead: String,
    /// nokta listesinin düzeni; boşsa dosyadan tahmin edilir
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<crate::Format>,
    /// nokta listesi coğrafiyse ya da yüksekliği elipsoitse geoitle kota çevrilir
    pub geoid: bool,
    /// aynı adlı noktalar ortalanır
    pub average: bool,
    /// dönüşümün ortak noktaları: `ad Y X Y′ X′`
    pub pairs: String,
    pub affine: bool,
    /// noktaların ekleneceği katman; boşsa arayüzün verdiği ad
    pub layer: String,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            book: String::new(),
            angle: Angle::Gon,
            direction: 10.0,
            distance: 5.0,
            distance_ppm: 5.0,
            centering: 2.0,
            refraction: 0.13,
            scale: 0.0,
            route: String::new(),
            back: String::new(),
            ahead: String::new(),
            format: None,
            geoid: true,
            average: true,
            pairs: String::new(),
            affine: false,
            layer: String::new(),
        }
    }
}
impl Settings {
    pub fn valid(&self) -> bool {
        let part = |v: f64, max: f64| (0.0..=max).contains(&v);
        self.direction > 0.0
            && part(self.direction, 1e5)
            && self.distance > 0.0
            && part(self.distance, 1e4)
            && part(self.distance_ppm, 1e4)
            && part(self.centering, 1e4)
            && self.refraction.abs() <= 2.0
            && self.scale.abs() <= 5000.0
    }
}

/// Bir duruşta bir noktaya bakışların ortalaması.
#[derive(Clone, Debug)]
pub struct Ray {
    pub to: usize,
    pub dir: Option<f64>,
    /// yatay uzaklık, indirgenmiş
    pub dist: Option<f64>,
    /// iki nokta arasındaki yükseklik farkı
    pub rise: Option<f64>,
    pub code: String,
    /// bakış sayısı ve aralarındaki en büyük doğrultu farkı
    pub count: usize,
    pub spread: f64,
}
#[derive(Clone, Debug)]
pub struct Set {
    pub at: usize,
    pub rays: Vec<Ray>,
    /// yatay eksen (kolimasyon) ve düşey daire sıfır hatası, iki yarım silsileden
    pub collimation: Option<f64>,
    pub index: Option<f64>,
}
/// İndirgenmiş defter; noktalar adlarının sırasıyla anılır.
#[derive(Clone, Debug, Default)]
pub struct Reduced {
    pub names: Vec<String>,
    pub fixed: Vec<Option<P2>>,
    pub level: Vec<Option<f64>>,
    pub sets: Vec<Set>,
    /// nivelman: from, to, fark, km
    pub lines: Vec<(usize, usize, f64, f64)>,
}
impl Reduced {
    pub fn index(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n == name)
    }
}

pub fn reduce(b: &Book, s: &Settings) -> Reduced {
    let mut out = Reduced::default();
    let mut index = HashMap::new();
    let mut id = |out: &mut Reduced, name: &str| {
        *index.entry(name.to_owned()).or_insert_with(|| {
            out.names.push(name.to_owned());
            out.fixed.push(None);
            out.level.push(None);
            out.names.len() - 1
        })
    };
    for k in &b.known {
        let i = id(&mut out, &k.name);
        out.fixed[i] = k.at.or(out.fixed[i]);
        out.level[i] = k.z.or(out.level[i]);
    }
    for t in &b.stations {
        let at = id(&mut out, &t.name);
        let mut order: Vec<(usize, Vec<Sight>)> = vec![];
        for shot in &t.shots {
            let to = id(&mut out, &shot.to);
            let k = order.iter().position(|o| o.0 == to).unwrap_or_else(|| {
                order.push((to, vec![]));
                order.len() - 1
            });
            let first = order[k].1.first().and_then(|a| a.hz);
            order[k].1.push(sight(shot, t.instrument, first, s));
        }
        let (mut col, mut zero) = (vec![], vec![]);
        for (_, v) in &order {
            let of = |second: bool, f: fn(&Sight) -> Option<f64>| {
                let a: Vec<f64> = v.iter().filter(|x| x.second == second).filter_map(f).collect();
                (!a.is_empty()).then(|| mean_angle(&a))
            };
            if let (Some(a), Some(b)) = (of(false, |x| x.hz), of(true, |x| x.hz)) {
                col.push(wrap(b - a) / 2.0);
            }
            if let (Some(a), Some(b)) = (of(false, |x| x.v), of(true, |x| x.v)) {
                zero.push(wrap(a - b) / 2.0);
            }
        }
        let average = |v: &[f64]| (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64);
        out.sets.push(Set {
            at,
            rays: order.into_iter().map(|(to, v)| gather(to, &v)).collect(),
            collimation: average(&col),
            index: average(&zero),
        });
    }
    for l in &b.levels {
        let ends = (id(&mut out, &l.from), id(&mut out, &l.to));
        out.lines.push((ends.0, ends.1, l.dh, l.km));
    }
    out
}

/// Birinci yarım silsileye çevrilmiş bakış.
struct Sight {
    second: bool,
    hz: Option<f64>,
    v: Option<f64>,
    dist: Option<f64>,
    rise: Option<f64>,
    code: String,
}
fn sight(shot: &crate::book::Shot, instrument: Option<f64>, first: Option<f64>, s: &Settings) -> Sight {
    let v = shot.v.map(|v| v.rem_euclid(TAU));
    // düşey açı yoksa ikinci yarım silsile, ilk bakıştan yarım daire farkıyla anlaşılır
    let second = v.map_or_else(|| first.zip(shot.hz).is_some_and(|(a, b)| wrap(b - a - PI).abs() < 0.5 * GON), |v| v > PI);
    let v = v.map(|v| if second { TAU - v } else { v });
    let hz = shot.hz.map(|h| (if second { h - PI } else { h }).rem_euclid(TAU));
    let flat = shot.dist.map(|d| v.map_or(d, |v| d * sin(v)));
    let rise = match (shot.dist, v, instrument, shot.target) {
        (Some(d), Some(v), Some(i), Some(t)) => {
            let h = d * sin(v);
            Some(d * cos(v) + i - t + (1.0 - s.refraction) * h * h / (2.0 * EARTH))
        }
        _ => None,
    };
    Sight { second, hz, v, dist: flat.map(|d| d * (1.0 + s.scale * 1e-6)), rise, code: shot.code.clone() }
}
fn gather(to: usize, v: &[Sight]) -> Ray {
    // iki yarım silsile eşit ağırlıklıdır; birinin fazla bakışı ortalamayı kaydırmaz
    let halves = |f: fn(&Sight) -> Option<f64>, mean: fn(&[f64]) -> f64| {
        let part = |second| {
            let a: Vec<f64> = v.iter().filter(|x| x.second == second).filter_map(f).collect();
            (!a.is_empty()).then(|| mean(&a))
        };
        let a: Vec<f64> = [part(false), part(true)].into_iter().flatten().collect();
        (!a.is_empty()).then(|| mean(&a))
    };
    let plain = |a: &[f64]| a.iter().sum::<f64>() / a.len() as f64;
    let dir = halves(|x| x.hz, mean_angle);
    let off = v.iter().filter_map(|x| Some(wrap(x.hz? - dir?)));
    let (lo, hi) = off.fold((0.0f64, 0.0f64), |(l, h), d| (l.min(d), h.max(d)));
    Ray {
        to,
        dir,
        dist: halves(|x| x.dist, plain),
        rise: halves(|x| x.rise, plain),
        code: v.iter().map(|x| &x.code).find(|c| !c.is_empty()).cloned().unwrap_or_default(),
        count: v.len(),
        spread: hi - lo,
    }
}

/// Bilinen noktalardan ölçülerle ulaşılan yaklaşık koordinatlar.
struct Guess<'a> {
    r: &'a Reduced,
    lengths: HashMap<(usize, usize), f64>,
}
impl Guess<'_> {
    fn length(&self, a: usize, b: usize) -> Option<f64> {
        self.lengths.get(&(a, b)).or_else(|| self.lengths.get(&(b, a))).copied()
    }
    fn expand(&self, xy: &mut [Option<P2>], turn: &mut [Option<f64>]) {
        loop {
            let mut grew = false;
            for (k, s) in self.r.sets.iter().enumerate() {
                if xy[s.at].is_none() {
                    let pairs = s.rays.iter().filter_map(|r| {
                        let (d, l) = (r.dir?, self.length(s.at, r.to)?);
                        Some(Common { name: String::new(), from: [l * sin(d), l * cos(d)], to: xy[r.to]? })
                    });
                    let pairs: Vec<Common> = pairs.collect();
                    if let Some(f) = transform::fit(&pairs, false).filter(|f| (f.scale[0] - 1.0).abs() < 0.2) {
                        xy[s.at] = Some(f.apply([0.0; 2]));
                        grew = true;
                    }
                }
                let Some(at) = xy[s.at] else { continue };
                if turn[k].is_none() {
                    // yönlendirme en uzak bilinen noktadan
                    let best = s
                        .rays
                        .iter()
                        .filter_map(|r| Some((xy[r.to]?, r.dir?)))
                        .max_by(|a, b| distance(at, a.0).total_cmp(&distance(at, b.0)));
                    turn[k] = best.map(|(p, d)| azimuth(at, p) - d);
                    grew |= turn[k].is_some();
                }
                let Some(w) = turn[k] else { continue };
                for r in &s.rays {
                    if let (None, Some(d), Some(l)) = (xy[r.to], r.dir, self.length(s.at, r.to)) {
                        xy[r.to] = Some([at[0] + l * sin(d + w), at[1] + l * cos(d + w)]);
                        grew = true;
                    }
                }
            }
            if !grew && !self.intersect(xy, turn) && !self.resect(xy) {
                return;
            }
        }
    }
    /// Önden kestirme: iki yönlendirilmiş duruştan yalnız doğrultuyla.
    fn intersect(&self, xy: &mut [Option<P2>], turn: &[Option<f64>]) -> bool {
        let mut rays: HashMap<usize, Vec<(P2, f64)>> = HashMap::new();
        for (s, w) in self.r.sets.iter().zip(turn) {
            let (Some(p), Some(w)) = (xy[s.at], w) else { continue };
            s.rays
                .iter()
                .filter(|r| xy[r.to].is_none())
                .filter_map(|r| Some((r.to, r.dir?)))
                .for_each(|(to, d)| rays.entry(to).or_default().push((p, d + w)));
        }
        let mut grew = false;
        for (to, v) in rays {
            let pairs = v.iter().enumerate().flat_map(|(i, a)| v[i + 1..].iter().map(move |b| (a, b)));
            // en dik kesişen ışınlar
            let Some((a, b)) = pairs.max_by(|a, b| sin(a.0 .1 - a.1 .1).abs().total_cmp(&sin(b.0 .1 - b.1 .1).abs())) else { continue };
            let det = sin(a.1 - b.1);
            if det.abs() < 0.05 {
                continue;
            }
            let (dx, dy) = (b.0[0] - a.0[0], b.0[1] - a.0[1]);
            let l = (dy * sin(b.1) - dx * cos(b.1)) / -det;
            if l > 0.0 {
                xy[to] = Some([a.0[0] + l * sin(a.1), a.0[1] + l * cos(a.1)]);
                grew = true;
            }
        }
        grew
    }
    /// Geriden kestirme: üç bilinen noktaya doğrultu (Pierlot ve Van Droogenbroeck, ToTal).
    fn resect(&self, xy: &mut [Option<P2>]) -> bool {
        for s in self.r.sets.iter().filter(|s| xy[s.at].is_none()).collect::<Vec<_>>() {
            let v: Vec<(P2, f64)> = s.rays.iter().filter_map(|r| Some((xy[r.to]?, r.dir?))).take(8).collect();
            let mut best: Option<(f64, P2)> = None;
            for i in 0..v.len() {
                for j in i + 1..v.len() {
                    for k in j + 1..v.len() {
                        if let Some(p) = three(v[i], v[j], v[k]).filter(|p| best.is_none_or(|b| p.0 > b.0)) {
                            best = Some(p);
                        }
                    }
                }
            }
            if let Some((_, p)) = best {
                xy[s.at] = Some(p);
                return true;
            }
        }
        false
    }
}
/// Üç noktadan geriden kestirme ve belirliliği (0: tehlikeli çember).
fn three(a: (P2, f64), b: (P2, f64), c: (P2, f64)) -> Option<(f64, P2)> {
    // açılar saat yönünün tersine
    let cot = |v: f64| 1.0 / tan(v);
    let (t12, t23) = (cot(a.1 - b.1), cot(b.1 - c.1));
    if !(t12.abs() < 1e6 && t23.abs() < 1e6 && (t12 + t23).abs() > 1e-9) {
        return None;
    }
    let t31 = (1.0 - t12 * t23) / (t12 + t23);
    let (x1, y1, x3, y3) = (a.0[0] - b.0[0], a.0[1] - b.0[1], c.0[0] - b.0[0], c.0[1] - b.0[1]);
    let (x12, y12) = (x1 + t12 * y1, y1 - t12 * x1);
    let (x23, y23) = (x3 - t23 * y3, y3 + t23 * x3);
    let (x31, y31) = (x3 + x1 + t31 * (y3 - y1), y3 + y1 - t31 * (x3 - x1));
    let k = x1 * x3 + y1 * y3 + t31 * (x1 * y3 - x3 * y1);
    let d = (x12 - x23) * (y23 - y31) - (y12 - y23) * (x23 - x31);
    let size = x1 * x1 + y1 * y1 + x3 * x3 + y3 * y3;
    let p = [b.0[0] + k * (y12 - y23) / d, b.0[1] + k * (x23 - x12) / d];
    (d.abs() > 1e-4 * size && p[0].is_finite() && p[1].is_finite()).then_some((d.abs() / size, p))
}

fn approximate(r: &Reduced) -> (Vec<Option<P2>>, Vec<Option<f64>>) {
    let mut lengths = HashMap::new();
    for s in &r.sets {
        s.rays.iter().filter_map(|x| Some((x.to, x.dist?))).for_each(|(to, d)| {
            lengths.insert((s.at, to), d);
        });
    }
    let g = Guess { r, lengths };
    let (mut xy, mut turn) = (r.fixed.clone(), vec![None; r.sets.len()]);
    g.expand(&mut xy, &mut turn);
    // yönlendirilemeyen parça kendi ekseninde kurulur, iki ortak noktayla oturtulur (yalnız iki ucu bilinen poligon gibi)
    let mut k = 0;
    while k < r.sets.len() {
        if turn[k].is_none() {
            let (mut local, mut w) = (vec![None; xy.len()], vec![None; r.sets.len()]);
            local[r.sets[k].at] = Some([0.0; 2]);
            w[k] = Some(0.0);
            g.expand(&mut local, &mut w);
            let common: Vec<Common> =
                local.iter().zip(&xy).filter_map(|(a, b)| Some(Common { name: String::new(), from: (*a)?, to: (*b)? })).collect();
            if let Some(f) = transform::fit(&common, false).filter(|f| (f.scale[0] - 1.0).abs() < 0.2) {
                for (a, b) in local.iter().zip(&mut xy) {
                    *b = b.or(a.map(|a| f.apply(a)));
                }
                g.expand(&mut xy, &mut turn);
                k = 0;
                continue;
            }
        }
        k += 1;
    }
    (xy, turn)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Known,
    /// ağda dengelenen
    Adjusted,
    /// tek duruştan ölçülen
    Detail,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Placed {
    pub name: String,
    pub kind: Kind,
    pub at: P2,
    pub z: Option<f64>,
    pub code: String,
    /// dengelenen noktada: Y, X standart sapması ve hata elipsi [a, b, semt (defterin birimiyle)], m
    pub s: Option<P2>,
    pub ellipse: Option<[f64; 3]>,
    pub sz: Option<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Measure {
    Direction,
    Distance,
    Height,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Residual {
    pub kind: Measure,
    pub from: String,
    pub to: String,
    /// açı defterin biriminde (gon ya da derece), uzunluk m
    pub value: f64,
    /// düzeltme: cc ya da saniye, mm
    pub v: f64,
    /// serbestlik payı
    pub r: f64,
    /// Pope'un τ değeri; sınırı aşan ölçü uyuşumsuzdur
    pub tau: Option<f64>,
    pub out: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Quality {
    pub s0: f64,
    pub dof: usize,
    /// τ sınırı; fazla ölçü yetmiyorsa yok
    pub limit: Option<f64>,
}
/// Duruşun denetimi; açılar cc ya da saniye.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Check {
    pub station: String,
    /// yönlendirme (dairenin sıfırının semti), defterin biriminde
    pub turn: Option<f64>,
    pub collimation: Option<f64>,
    pub index: Option<f64>,
    /// bakışlar arasındaki en büyük fark ve noktası
    pub spread: f64,
    pub worst: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Solution {
    pub points: Vec<Placed>,
    pub residuals: Vec<Residual>,
    pub plan: Option<Quality>,
    pub height: Option<Quality>,
    pub checks: Vec<Check>,
    /// koordinatı ölçülerden bulunamayan noktalar
    pub missing: Vec<String>,
    /// defterin anlaşılmayan satırları
    pub bad: Vec<usize>,
}

/// Defterin birimindeki küçük açı: cc ya da saniye.
pub fn small(angle: Angle) -> f64 {
    match angle {
        Angle::Gon => CC,
        Angle::Degree => Angle::Degree.unit() / 3600.0,
    }
}

pub fn solve(book: &Book, s: &Settings) -> Result<Solution, Fault> {
    let r = reduce(book, s);
    let mut out = Solution { bad: book.bad.clone(), ..Solution::default() };
    let n = r.names.len();
    let (mut xy, mut turn) = approximate(&r);

    // ağ: bilinen ve durulan noktalar ile birden çok duruştan görülenler
    let mut seen = vec![0usize; n];
    r.sets.iter().flat_map(|t| &t.rays).filter(|x| x.dir.is_some() || x.dist.is_some()).for_each(|x| seen[x.to] += 1);
    let mut net: Vec<bool> = (0..n).map(|i| r.fixed[i].is_some() || seen[i] > 1).collect();
    r.sets.iter().for_each(|t| net[t.at] = true);
    r.lines.iter().for_each(|l| (net[l.0], net[l.1]) = (true, true));

    let mut col = vec![usize::MAX; n];
    let mut ids = vec![];
    for i in (0..n).filter(|i| net[*i] && xy[*i].is_some()) {
        col[i] = ids.len();
        ids.push(i);
    }
    let (mut obs, mut names, mut sets) = (vec![], vec![], 0);
    for (t, w) in r.sets.iter().zip(&turn).filter(|(t, _)| xy[t.at].is_some()) {
        let mut any = false;
        for x in t.rays.iter().filter(|x| col[x.to] != usize::MAX) {
            let (Some(a), Some(b)) = (xy[t.at], xy[x.to]) else { continue };
            let far = distance(a, b).max(1e-3);
            let center = s.centering / 1000.0;
            if let (Some(value), true) = (x.dir, w.is_some()) {
                any = true;
                let sigma = pegax_geom::math::hypot(s.direction * CC, center / far);
                obs.push(Obs { seen: Seen::Direction { set: sets, from: col[t.at], to: col[x.to] }, value, sigma });
                names.push((t.at, x.to));
            }
            if let Some(value) = x.dist {
                let sigma = pegax_geom::math::hypot((s.distance + s.distance_ppm * value / 1000.0) / 1000.0, center);
                obs.push(Obs { seen: Seen::Distance { from: col[t.at], to: col[x.to] }, value, sigma });
                names.push((t.at, x.to));
            }
        }
        sets += usize::from(any);
    }
    let (unit, tiny) = (s.angle.unit(), small(s.angle));
    let mut cov = vec![None; n];
    if !obs.is_empty() {
        let start: Vec<P2> = ids.iter().filter_map(|i| xy[*i]).collect();
        let fixed: Vec<bool> = ids.iter().map(|i| r.fixed[*i].is_some()).collect();
        let a = net::adjust(&start, &fixed, &obs)?;
        for (k, i) in ids.iter().enumerate() {
            xy[*i] = Some(a.xy[k]);
            cov[*i] = (!fixed[k]).then_some(a.cov[k]);
        }
        let limit = lsq::tau(a.fit.dof, obs.len());
        for ((o, (from, to)), (v, part)) in obs.iter().zip(&names).zip(a.fit.v.iter().zip(&a.fit.r)) {
            let (kind, value, v) = match o.seen {
                Seen::Distance { .. } => (Measure::Distance, o.value, v * 1000.0),
                _ => (Measure::Direction, o.value / unit, v / tiny),
            };
            let scale = if kind == Measure::Distance { 1000.0 } else { 1.0 / tiny };
            out.residuals.push(residual(kind, &r, (*from, *to), value, v, *part, a.fit.s0 * o.sigma * scale, limit));
        }
        out.plan = Some(Quality { s0: a.fit.s0, dof: a.fit.dof, limit });
    }
    // dengelenmiş yönlendirme; detay noktaları onunla
    for (t, w) in r.sets.iter().zip(&mut turn) {
        let Some(at) = xy[t.at] else { continue };
        let v: Vec<(f64, f64)> =
            t.rays.iter().filter(|x| net[x.to]).filter_map(|x| Some((azimuth(at, xy[x.to]?) - x.dir?, distance(at, xy[x.to]?)))).collect();
        if let Some(first) = v.first().map(|a| a.0) {
            let weight = |d: f64| {
                let c = s.centering / 1000.0 / d.max(1e-3);
                1.0 / (s.direction * CC * s.direction * CC + c * c)
            };
            let (num, den) = v.iter().fold((0.0, 0.0), |(a, b), (t, d)| (a + weight(*d) * wrap(t - first), b + weight(*d)));
            *w = Some(first + num / den);
        }
        let Some(w) = *w else { continue };
        for x in t.rays.iter().filter(|x| !net[x.to]) {
            if let (Some(d), Some(l)) = (x.dir, x.dist) {
                xy[x.to] = Some([at[0] + l * sin(d + w), at[1] + l * cos(d + w)]);
            }
        }
    }

    // kotlar: ağ noktaları arasındaki yükseklik farkları ve nivelman birlikte
    let mut rises = vec![];
    for t in &r.sets {
        for (x, rise) in t.rays.iter().filter(|x| net[x.to]).filter_map(|x| Some((x, x.rise?))) {
            let tilt = x.dist.unwrap_or(0.0) * s.direction * CC;
            // alet ve işaret yüksekliği cm inceliğindedir: 3 mm
            rises.push(Rise { from: t.at, to: x.to, value: rise, sigma: pegax_geom::math::hypot(tilt, 0.003) });
        }
    }
    // yardımcı nivelman ±2,5 mm/√km (BÖHHBÜY md. 36)
    rises.extend(r.lines.iter().map(|&(from, to, value, km)| Rise { from, to, value, sigma: 0.0025 * km.sqrt() }));
    let h = net::level(&r.level, &rises)?;
    let mut z = h.z;
    if let Some(f) = &h.fit {
        let limit = lsq::tau(f.dof, f.v.len());
        let used = rises.iter().zip(&h.v).filter_map(|(o, v)| Some((o, (*v)?)));
        for ((o, v), part) in used.zip(&f.r) {
            out.residuals.push(residual(Measure::Height, &r, (o.from, o.to), o.value, v * 1000.0, *part, f.s0 * o.sigma * 1000.0, limit));
        }
        out.height = Some(Quality { s0: f.s0, dof: f.dof, limit });
    }
    for t in &r.sets {
        let Some((base, _)) = z[t.at] else { continue };
        t.rays.iter().filter(|x| !net[x.to]).filter_map(|x| Some((x.to, x.rise?))).for_each(|(to, d)| z[to] = Some((base + d, 0.0)));
    }

    let mut codes = vec![""; n];
    for x in r.sets.iter().flat_map(|t| &t.rays).filter(|x| !x.code.is_empty()) {
        codes[x.to] = &x.code;
    }
    for i in 0..n {
        let Some(at) = xy[i] else {
            out.missing.push(r.names[i].clone());
            continue;
        };
        let kind = match (r.fixed[i].is_some(), net[i]) {
            (true, _) => Kind::Known,
            (_, true) => Kind::Adjusted,
            _ => Kind::Detail,
        };
        out.points.push(Placed {
            name: r.names[i].clone(),
            kind,
            at,
            z: z[i].map(|z| z.0),
            code: codes[i].to_owned(),
            s: cov[i].map(|c: [f64; 3]| [c[0].sqrt(), c[2].sqrt()]),
            ellipse: cov[i].map(|c| {
                let e = lsq::ellipse(c);
                [e[0], e[1], e[2] / unit]
            }),
            sz: z[i].map(|z| z.1).filter(|s| *s > 0.0),
        });
    }
    for (t, w) in r.sets.iter().zip(&turn) {
        let worst = t.rays.iter().filter(|x| x.count > 1).max_by(|a, b| a.spread.total_cmp(&b.spread));
        out.checks.push(Check {
            station: r.names[t.at].clone(),
            turn: w.map(|w| w.rem_euclid(TAU) / unit),
            collimation: t.collimation.map(|v| v / tiny),
            index: t.index.map(|v| v / tiny),
            spread: worst.map_or(0.0, |x| x.spread / tiny),
            worst: worst.map(|x| r.names[x.to].clone()).unwrap_or_default(),
        });
    }
    Ok(out)
}
#[allow(clippy::too_many_arguments)] // tek yerden, yalnız kayıt kurmak için
fn residual(
    kind: Measure,
    r: &Reduced,
    (from, to): (usize, usize),
    value: f64,
    v: f64,
    part: f64,
    sigma: f64,
    limit: Option<f64>,
) -> Residual {
    // serbestlik payı olmayan ölçü denetlenemez
    let tau = (part > 1e-6 && sigma > 0.0).then(|| v.abs() / (sigma * part.sqrt())).filter(|_| limit.is_some());
    let out = tau.zip(limit).is_some_and(|(t, l)| t > l);
    Residual { kind, from: r.names[from].clone(), to: r.names[to].clone(), value, v, r: part, tau, out }
}
