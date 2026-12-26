//! Platformlu arazi düzenleme: her platformdan aşağı dolgu, yukarı kazı şevi iner ve çıkar. Tasarım yüzeyi, zeminin dolgu
//! şevlerinin üst zarfı ile kazı şevlerinin alt zarfı arasına sıkıştırılmış halidir; iki zarf birbirini geçiyorsa komşu
//! platformların şevleri aralarına sığmıyordur ve istinat duvarı gerekir.
//!
//! Hacim kare ağdan toplanır; taşıma planı toplam hacim × uzaklığı en az yapan ulaştırma problemidir.

use crate::raster::{box_of, dist, inside, nearest, ring, signed_area, Raster, P2};
use pegax_geom::math::{cos, sin};

/// Hesap ağının en çok hücresi ve en küçük hücresi, m.
const CELLS: f64 = 250_000.0;
const FINE: f64 = 0.1;
/// Bu kadar kot farkı değişiklik sayılmaz (m).
const SAME: f64 = 0.01;
/// Saha dışına taşımanın ek maliyeti: malzeme önce saha içinde kullanılır.
const OUTSIDE: f64 = 1e5;
/// En çok platform.
pub const MAX: usize = 100;

#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    pub ring: Vec<P2>,
    /// ağırlık merkezindeki kot
    pub z: f64,
    /// yüzeyin aşağı indiği yön: kuzeyden saat yönünde derece
    pub fall: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rules {
    /// yatay : 1
    pub cut: f64,
    pub fill: f64,
    /// platformun drenaj eğimi (m/m)
    pub drain: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Invalid,
    /// platform kapalı, basit bir çokgen değil
    Pad(usize),
    /// platformların altında zemin yok
    Ground,
    /// şevler zemine kavuşmuyor
    Open,
}

/// Hazırlanmış platform: çizgi, merkez, merkezden geçen düzlemin eğimi.
struct Plane {
    ring: Vec<P2>,
    at: P2,
    z: f64,
    g: P2,
}
/// Bir yerdeki tasarım: kot, duvar yüksekliği (yoksa 0) ve iki şevin uzaklık farkı.
#[derive(Clone, Copy)]
struct At {
    z: f64,
    wall: f64,
    lead: f64,
}
pub struct Design {
    pads: Vec<Plane>,
    rules: Rules,
}

fn centroid(r: &[P2]) -> P2 {
    let o = r[0];
    let mut s = [0.0; 3];
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        let (a, b) = ([a[0] - o[0], a[1] - o[1]], [b[0] - o[0], b[1] - o[1]]);
        let c = a[0] * b[1] - b[0] * a[1];
        s = [s[0] + c, s[1] + c * (a[0] + b[0]), s[2] + c * (a[1] + b[1])];
    }
    [o[0] + s[1] / (3.0 * s[0]), o[1] + s[2] / (3.0 * s[0])]
}

impl Design {
    pub fn new(pads: &[Pad], rules: Rules) -> Result<Design, Fault> {
        let good = |v: f64| (0.01..=20.0).contains(&v);
        if pads.is_empty() || pads.len() > MAX || !good(rules.cut) || !good(rules.fill) || !(0.0..=0.2).contains(&rules.drain) {
            return Err(Fault::Invalid);
        }
        let one = |(i, p): (usize, &Pad)| {
            let r = ring(&p.ring).ok_or(Fault::Pad(i))?;
            if !p.z.is_finite() || !p.fall.is_finite() {
                return Err(Fault::Invalid);
            }
            let w = p.fall.to_radians();
            Ok(Plane { at: centroid(&r), ring: r, z: p.z, g: [-rules.drain * sin(w), -rules.drain * cos(w)] })
        };
        Ok(Design { pads: pads.iter().enumerate().map(one).collect::<Result<_, _>>()?, rules })
    }
    /// Platform çizgisi (saat yönünün tersine).
    pub fn ring(&self, i: usize) -> &[P2] {
        &self.pads[i].ring
    }
    pub fn pad_z(&self, i: usize, q: P2) -> f64 {
        let p = &self.pads[i];
        p.z + p.g[0] * (q[0] - p.at[0]) + p.g[1] * (q[1] - p.at[1])
    }
    fn at(&self, p: P2, ground: f64) -> At {
        // `max` ve `min` NaN'ı atlar: zeminin olmadığı yerde koni kotu uydurulmasın
        if ground.is_nan() {
            return At { z: f64::NAN, wall: 0.0, lead: f64::NAN };
        }
        let (mut top, mut low) = ([f64::INFINITY, 0.0], [f64::NEG_INFINITY, 0.0]);
        for (i, pad) in self.pads.iter().enumerate() {
            let q = if inside(&pad.ring, p) { p } else { nearest(&pad.ring, p).0 };
            let (d, z) = (dist(p, q), self.pad_z(i, q));
            if z + d / self.rules.cut < top[0] {
                top = [z + d / self.rules.cut, d];
            }
            if z - d / self.rules.fill > low[0] {
                low = [z - d / self.rules.fill, d];
            }
        }
        if low[0] <= top[0] {
            return At { z: ground.max(low[0]).min(top[0]), wall: 0.0, lead: f64::NAN };
        }
        At { z: if top[1] < low[1] { top[0] } else { low[0] }, wall: low[0] - top[0], lead: top[1] - low[1] }
    }
    pub fn z_at(&self, p: P2, ground: f64) -> f64 {
        self.at(p, ground).z
    }
    /// En yakın platform.
    fn owner(&self, p: P2) -> usize {
        let d = self.pads.iter().map(|q| if inside(&q.ring, p) { 0.0 } else { dist(p, nearest(&q.ring, p).0) });
        d.enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |m| m.0)
    }
}

/// Hacim ve ağırlık merkezi.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pile {
    pub volume: f64,
    pub at: P2,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grading {
    pub cut: f64,
    pub fill: f64,
    pub cut_area: f64,
    pub fill_area: f64,
    /// platform başına, en yakın platforma yazılan kazı ve dolgu
    pub pads: Vec<[Pile; 2]>,
    pub areas: Vec<f64>,
    /// istinat duvarının en büyük yüksekliği, boyu ve plandaki yeri
    pub wall: P2,
    pub walls: Vec<Vec<P2>>,
    /// parsel dışında değişen alan ve oradaki en büyük kot farkı
    pub outside: P2,
    /// üst üste binen platformlar
    pub overlap: Vec<[usize; 2]>,
    /// şevler zemini bilinmeyen yere taşıyor
    pub clipped: bool,
    pub ground: Raster,
    pub design: Raster,
}

fn active(dz: f64) -> bool {
    dz.abs() > 1e-6
}

pub fn solve(ground: impl Fn(f64, f64) -> f64, design: &Design, parcel: Option<&[P2]>, cells: Option<f64>) -> Result<Grading, Fault> {
    let parcel = parcel.map(|p| ring(p).ok_or(Fault::Invalid)).transpose()?;
    let core = box_of(design.pads.iter().flat_map(|p| &p.ring));
    let change = |p: P2| {
        let g = ground(p[0], p[1]);
        design.at(p, g).z - g
    };
    // duvarlı yerde de tasarım zeminden ayrılır, ağ onu da içine alır
    let diff = Raster::settle(core, FINE, cells.unwrap_or(CELLS), change, active).ok_or(Fault::Open)?;
    let mut out = Grading { pads: vec![Default::default(); design.pads.len()], clipped: diff.clipped(active), ..Default::default() };
    out.areas = design.pads.iter().map(|p| signed_area(&p.ring)).collect();
    out.ground = diff.map(|k| {
        let p = diff.center(k);
        ground(p[0], p[1])
    });
    out.design = diff.map(|k| out.ground.v[k] + diff.v[k]);
    let one = diff.cell * diff.cell;
    let mut lead = diff.map(|_| f64::NAN);
    for (k, dz) in diff.v.iter().enumerate() {
        let p = diff.center(k);
        if dz.is_nan() {
            out.clipped |= design.pads.iter().any(|q| inside(&q.ring, p));
            continue;
        }
        let at = design.at(p, out.ground.v[k]);
        if at.wall > 0.0 {
            out.wall[0] = out.wall[0].max(at.wall);
            lead.v[k] = at.lead;
        }
        if !active(*dz) {
            continue;
        }
        let v = dz.abs() * one;
        let side = usize::from(*dz > 0.0);
        *(if side == 0 { &mut out.cut } else { &mut out.fill }) += v;
        *(if side == 0 { &mut out.cut_area } else { &mut out.fill_area }) += one;
        let pile = &mut out.pads[design.owner(p)][side];
        pile.volume += v;
        (0..2).for_each(|i| pile.at[i] += v * (p[i] - core[i]));
        if dz.abs() > SAME && parcel.as_ref().is_some_and(|r| !inside(r, p)) {
            out.outside = [out.outside[0] + one, out.outside[1].max(dz.abs())];
        }
    }
    if out.ground.v.iter().all(|v| v.is_nan()) {
        return Err(Fault::Ground);
    }
    for pile in out.pads.iter_mut().flatten().filter(|p| p.volume > 0.0) {
        pile.at = [0, 1].map(|i| core[i] + pile.at[i] / pile.volume);
    }
    out.walls = lead.contour(0.0);
    out.wall[1] = out.walls.iter().flat_map(|w| w.windows(2)).map(|w| dist(w[0], w[1])).sum();
    for (i, a) in design.pads.iter().enumerate() {
        for (j, b) in design.pads.iter().enumerate().skip(i + 1) {
            // kenara değmek binmek değildir
            let deep =
                |a: &Plane, b: &Plane| a.ring.iter().chain([&a.at]).any(|p| inside(&b.ring, *p) && dist(nearest(&b.ring, *p).0, *p) > 1e-3);
            let cross = || {
                let edges = |r: &[P2]| (0..r.len()).map(|k| [r[k], r[(k + 1) % r.len()]]).collect::<Vec<_>>();
                let turn = |a: P2, b: P2, c: P2| ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) / dist(a, b);
                let apart = |a: f64, b: f64| (a > 1e-3 && b < -1e-3) || (a < -1e-3 && b > 1e-3);
                let (u, v) = (edges(&a.ring), edges(&b.ring));
                u.iter().any(|[a, b]| {
                    v.iter().any(|[c, d]| apart(turn(*a, *b, *c), turn(*a, *b, *d)) && apart(turn(*c, *d, *a), turn(*c, *d, *b)))
                })
            };
            if deep(a, b) || deep(b, a) || cross() {
                out.overlap.push([i, j]);
            }
        }
    }
    Ok(out)
}

/// Kazıyı dolguya eşitleyen ortak kot kaydırması, cm'ye yuvarlanmış.
pub fn balance(ground: impl Fn(f64, f64) -> f64, pads: &[Pad], rules: Rules) -> Result<f64, Fault> {
    let net = |by: f64| {
        let moved: Vec<Pad> = pads.iter().map(|p| Pad { z: p.z + by, ..p.clone() }).collect();
        solve(&ground, &Design::new(&moved, rules)?, None, Some(CELLS / 12.0)).map(|g| g.cut - g.fill)
    };
    let start = net(0.0)?;
    // kök yukarıda (kazı çoksa) ya da aşağıda; adım büyüyerek aranır
    let up = if start > 0.0 { 1.0 } else { -1.0 };
    let (mut near, mut far) = (0.0, 0.5);
    while net(up * far)? * up > 0.0 {
        near = far;
        far *= 2.0;
        if far > 200.0 {
            return Err(Fault::Open);
        }
    }
    while far - near > 1e-3 {
        let m = (near + far) / 2.0;
        *(if net(up * m)? * up > 0.0 { &mut near } else { &mut far }) = m;
    }
    Ok((up * (near + far) * 50.0).round() / 100.0)
}

/// Kademeli yapım: kazı üstten iner, dolgu alttan yükselir. Hacim ile kot arasındaki kesin (parçalı doğrusal) bağ.
pub struct Stages {
    /// (hacim, kot); hacme göre artan
    cut: Vec<P2>,
    fill: Vec<P2>,
}
impl Stages {
    pub fn new(g: &Grading) -> Stages {
        let one = g.ground.cell * g.ground.cell;
        let side = |sign: f64| {
            // kazıda kot eksi alınır: ikisi de "başladığı yerden biten yere" yükselir
            let mut e: Vec<P2> = vec![];
            for (a, b) in g.ground.v.iter().zip(&g.design.v).filter(|(a, b)| (**b - **a) * sign > 1e-6) {
                e.extend([[a * sign, one], [b * sign, -one]]);
            }
            e.sort_by(|a, b| a[0].total_cmp(&b[0]).then(b[1].total_cmp(&a[1])));
            let (mut out, mut v, mut open) = (Vec::with_capacity(e.len()), 0.0, 0.0);
            for (i, x) in e.iter().enumerate() {
                v += if i > 0 { open * (x[0] - e[i - 1][0]) } else { 0.0 };
                open += x[1];
                out.push([v, x[0] * sign]);
            }
            out
        };
        Stages { cut: side(-1.0), fill: side(1.0) }
    }
    /// `moved` m³ taşınınca kazının indiği ve dolgunun yükseldiği kot; o iş yoksa `None`.
    pub fn at(&self, moved: f64) -> [Option<f64>; 2] {
        [&self.cut, &self.fill].map(|l| {
            let last = l.last()?;
            let i = l.partition_point(|p| p[0] < moved);
            Some(match (i.checked_sub(1).map(|i| l[i]), l.get(i)) {
                (None, _) => l[0][1],
                (_, None) => last[1],
                (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (moved - a[0]) / (b[0] - a[0]),
            })
        })
    }
}

/// `from`/`to`: platform; `None` saha dışı (ödünç ya da döküm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub volume: f64,
    pub length: f64,
    pub line: [P2; 2],
}

/// En az hacim × uzaklıkla taşıma: kazı önce dolguya gider, fazlası kapıdan çıkar, eksiği kapıdan gelir. Ardışık en kısa
/// yollarla en ucuz akış.
pub fn haul(pads: &[[Pile; 2]], gate: P2) -> Vec<Move> {
    let side =
        |k: usize| pads.iter().enumerate().filter(move |p| p.1[k].volume > 0.5).map(move |p| (Some(p.0), p.1[k])).collect::<Vec<_>>();
    let (mut from, mut to) = (side(0), side(1));
    let sum = |l: &[(Option<usize>, Pile)]| l.iter().map(|p| p.1.volume).sum::<f64>();
    let net = sum(&from) - sum(&to);
    // fark kapıda kapanır
    let end = (None, Pile { volume: net.abs(), at: gate });
    if net.abs() > 0.0 {
        if net > 0.0 { &mut to } else { &mut from }.push(end);
    }
    let (n, m) = (from.len(), to.len());
    let cost = |i: usize, j: usize| dist(from[i].1.at, to[j].1.at) + if from[i].0.is_none() || to[j].0.is_none() { OUTSIDE } else { 0.0 };
    let mut flow = vec![0.0f64; n * m];
    let mut left: Vec<f64> = from.iter().map(|p| p.1.volume).collect();
    let mut room: Vec<f64> = to.iter().map(|p| p.1.volume).collect();
    const DUST: f64 = 1e-7;
    // her tur en az bir kaynağı, hedefi ya da akışı tüketir
    for _ in 0..50 * (n + m + 1) * (n + m + 1) {
        // Bellman–Ford: düğümler kaynaklar, sonra hedefler
        let mut d: Vec<f64> = (0..n + m).map(|v| if v < n && left[v] > DUST { 0.0 } else { f64::INFINITY }).collect();
        let mut via = vec![usize::MAX; n + m];
        loop {
            let mut better = false;
            for i in 0..n {
                for j in 0..m {
                    let c = cost(i, j);
                    if d[i] + c < d[n + j] - 1e-9 {
                        (d[n + j], via[n + j], better) = (d[i] + c, i, true);
                    }
                    if flow[i * m + j] > DUST && d[n + j] - c < d[i] - 1e-9 {
                        (d[i], via[i], better) = (d[n + j] - c, n + j, true);
                    }
                }
            }
            if !better {
                break;
            }
        }
        let Some(end) = (0..m).filter(|j| room[*j] > DUST && d[n + j].is_finite()).min_by(|a, b| d[n + a].total_cmp(&d[n + b])) else {
            break;
        };
        let mut path = vec![n + end];
        while let Some(&v) = path.last().filter(|v| via[**v] != usize::MAX) {
            path.push(via[v]);
        }
        let start = path[path.len() - 1];
        let steps: Vec<(usize, f64)> =
            path.windows(2).map(|w| if w[0] >= n { (w[1] * m + w[0] - n, 1.0) } else { (w[0] * m + w[1] - n, -1.0) }).collect();
        let back = steps.iter().filter(|s| s.1 < 0.0).map(|s| flow[s.0]);
        let push = back.fold(left[start].min(room[end]), f64::min);
        steps.iter().for_each(|(k, s)| flow[*k] += s * push);
        left[start] -= push;
        room[end] -= push;
    }
    let one = |k: usize| {
        let (a, b) = (from[k / m], to[k % m]);
        Move { from: a.0, to: b.0, volume: flow[k], length: dist(a.1.at, b.1.at), line: [a.1.at, b.1.at] }
    };
    (0..n * m).filter(|k| flow[*k] > 0.5).map(one).collect()
}

/// Makine ve kamyon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fleet {
    pub excavators: f64,
    /// yerinde m³/saat, makine başına
    pub rate: f64,
    pub hours: f64,
    /// kamyon kasası, gevşek m³
    pub capacity: f64,
    pub swell: f64,
    /// yükleme, boşaltma ve manevra, dakika
    pub fixed: f64,
    /// ortalama hız, km/saat
    pub speed: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Work {
    /// yerinde m³/gün
    pub daily: f64,
    pub days: f64,
    /// saha içi ve saha dışı sefer
    pub trips: [f64; 2],
    /// hacimle ağırlıklı ortalama taşıma (saha içi), m
    pub average: f64,
    /// dakika
    pub cycle: f64,
    pub trucks: f64,
}
/// Kamyon sayısı, bütün taşımanın hacimle ağırlıklı ortalama uzaklığında makineleri bekletmeyen en az sayıdır.
pub fn work(f: &Fleet, g: &Grading, moves: &[Move]) -> Work {
    let inner = |m: &&Move| m.from.is_some() && m.to.is_some();
    let sum = |on: bool| moves.iter().filter(|m| inner(m) == on).fold([0.0; 2], |s, m| [s[0] + m.volume, s[1] + m.volume * m.length]);
    let (own, out) = (sum(true), sum(false));
    let mean = |v: P2| if v[0] > 0.0 { v[1] / v[0] } else { 0.0 };
    let daily = f.excavators * f.rate * f.hours;
    let cycle = f.fixed + 2.0 * mean([own[0] + out[0], own[1] + out[1]]) / (f.speed * 1000.0 / 60.0);
    let need = f.excavators * f.rate * f.swell / (f.capacity * 60.0 / cycle);
    let trips = [own[0], out[0]].map(|v| (v * f.swell / f.capacity - 1e-9).ceil().max(0.0));
    Work {
        daily,
        days: g.cut.max(g.fill) / daily,
        trips,
        average: mean(own),
        cycle,
        trucks: if moves.is_empty() { 0.0 } else { (need - 1e-9).ceil() },
    }
}

/// `a`–`b` boyunca (uzaklık, zemin, tasarım).
pub fn section(ground: impl Fn(f64, f64) -> f64, design: &Design, [a, b]: [P2; 2]) -> Vec<[f64; 3]> {
    let l = dist(a, b);
    let n = (l / 0.25).ceil().clamp(1.0, 4000.0);
    let at = |i: usize| {
        let t = i as f64 / n;
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let g = ground(p[0], p[1]);
        [l * t, g, design.z_at(p, g)]
    };
    (0..=n as usize).map(at).filter(|p| !p[1].is_nan()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    const O: P2 = [465_000.0, 4_204_000.0];
    fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P2> {
        [[x0, y0], [x1, y0], [x1, y1], [x0, y1]].map(|p| [O[0] + p[0], O[1] + p[1]]).to_vec()
    }
    fn pad(r: [f64; 4], z: f64, fall: f64) -> Pad {
        Pad { ring: rect(r[0], r[1], r[2], r[3]), z, fall }
    }
    #[track_caller]
    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} ≠ {b}");
    }
    const RULES: Rules = Rules { cut: 1.0, fill: 1.5, drain: 0.0 };

    /// Düz zeminde tek platform: dolgu ve kazı, köşeleri koni olan kesik piramidin kapalı formülü.
    #[test]
    fn single_pad_matches_the_closed_form() {
        let v = |h: f64, n: f64| 600.0 * h + 100.0 * n * h * h / 2.0 + PI * n * n * h * h * h / 3.0;
        for (z, n) in [(103.0, 1.5), (97.0, 1.0)] {
            let d = Design::new(&[pad([0.0, 0.0, 30.0, 20.0], z, 0.0)], RULES).unwrap();
            let g = solve(|_, _| 100.0, &d, Some(&rect(-3.5, -50.0, 80.0, 70.0)), None).unwrap();
            let (now, other) = if z > 100.0 { (g.fill, g.cut) } else { (g.cut, g.fill) };
            near(now, v(3.0, n), 1e-3);
            assert_eq!((other, g.wall, g.clipped, g.overlap.len()), (0.0, [0.0; 2], false, 0));
            // dolgu şevi batıda 4,5 m, kazı 3 m uzanır; parsel 3,5 m'de
            assert_eq!(g.outside[0] > 0.0, z > 100.0);
            if z > 100.0 {
                near(g.outside[1], 1.0 / 1.5, 0.05);
                let pile = g.pads[0][1];
                near(pile.at[0] - O[0], 15.0, 1e-3);
                near(pile.at[1] - O[1], 10.0, 1e-3);
            }
        }
    }

    /// Tasarımdaki örnek (0,5 m ağla kazı 2429,6 · dolgu 1712,4).
    fn example() -> (Vec<Pad>, Rules) {
        let p = [
            pad([15.0, 12.0, 55.0, 37.0], 102.0, 180.0),
            pad([70.0, 42.0, 110.0, 67.0], 108.5, 180.0),
            pad([112.0, 75.0, 147.0, 97.0], 110.5, 180.0),
        ];
        (p.to_vec(), Rules { drain: 0.01, ..RULES })
    }
    fn wavy(x: f64, y: f64) -> f64 {
        let (x, y) = (x - O[0], y - O[1]);
        100.0 + 0.08 * y + 0.03 * x + 0.8 * (x / 25.0).sin() * (y / 30.0).cos()
    }
    #[test]
    fn design_example() {
        let (pads, rules) = example();
        let d = Design::new(&pads, rules).unwrap();
        let g = solve(wavy, &d, Some(&rect(5.0, 5.0, 155.0, 105.0)), None).unwrap();
        near(g.cut, 2429.6, 2e-3);
        near(g.fill, 1712.4, 2e-3);
        assert!(g.overlap.is_empty());
        near(g.pads.iter().map(|p| p[0].volume).sum(), g.cut, 1e-9);
        let moves = haul(&g.pads, [O[0] + 80.0, O[1] + 5.0]);
        // çıkan ve giren hacimler tutar
        for (i, p) in g.pads.iter().enumerate() {
            let sum = |f: &dyn Fn(&&Move) -> bool| moves.iter().filter(f).map(|m| m.volume).sum::<f64>();
            assert!((sum(&|m| m.from == Some(i)) - p[0].volume).abs() < 2.0 && (sum(&|m| m.to == Some(i)) - p[1].volume).abs() < 2.0);
        }
        near(moves.iter().filter(|m| m.to.is_none()).map(|m| m.volume).sum(), g.cut - g.fill, 1e-3);
        let by = balance(wavy, &pads, rules).unwrap();
        let level: Vec<Pad> = pads.iter().map(|p| Pad { z: p.z + by, ..p.clone() }).collect();
        let g = solve(wavy, &Design::new(&level, rules).unwrap(), None, None).unwrap();
        // 1 cm'nin hacmi kadar
        assert!((g.cut - g.fill).abs() < 0.01 * (g.cut_area + g.fill_area) + 10.0, "{by} {} {}", g.cut, g.fill);
    }

    /// Kademeli kotlar: o kota kadar kazılan ve serilen hacim taşınana eşittir.
    #[test]
    fn stages_move_the_asked_volume() {
        let (pads, rules) = example();
        let g = solve(wavy, &Design::new(&pads, rules).unwrap(), None, Some(20_000.0)).unwrap();
        let (s, one) = (Stages::new(&g), g.ground.cell * g.ground.cell);
        for v in [1.0, 400.0, 1500.0, 2400.0] {
            let [c, f] = s.at(v).map(Option::unwrap);
            let each = g.ground.v.iter().zip(&g.design.v);
            let cut: f64 = each.clone().filter(|(g, z)| z < g).map(|(g, z)| (g - z.max(c)).max(0.0) * one).sum();
            let fill: f64 = each.filter(|(g, z)| z > g).map(|(g, z)| (z.min(f) - g).max(0.0) * one).sum();
            near(cut, v.min(g.cut), 1e-6);
            near(fill, v.min(g.fill), 1e-6);
        }
    }

    /// İki platform arasına sığmayan şev: 4 m kot farkı, 2 m aralık. Orta çizgide zarflar arası, aralık ve eğimlerden bulunur.
    #[test]
    fn a_wall_is_needed_between_close_pads() {
        let pads = [pad([0.0, 0.0, 20.0, 30.0], 100.0, 0.0), pad([22.0, 0.0, 42.0, 30.0], 104.0, 0.0)];
        let d = Design::new(&pads, RULES).unwrap();
        let g = solve(|_, _| 102.0, &d, None, None).unwrap();
        // F − C = 4 − x/1 − (2 − x)/1,5: en büyüğü alttaki platformun kenarında
        near(g.wall[0], 4.0 - 2.0 / 1.5, 0.03);
        assert_eq!(g.walls.len(), 1);
        assert!(g.wall[1] >= 29.5, "{:?}", g.wall);
        let mid = g.walls[0].iter().filter(|p| (5.0..25.0).contains(&(p[1] - O[1]))).all(|p| (p[0] - O[0] - 21.0).abs() < 0.02);
        assert!(mid);
        // değen platformlar üst üste sayılmaz, binenler sayılır
        let two = |x: f64| [pad([0.0, 0.0, 20.0, 30.0], 100.0, 0.0), pad([x, 5.0, x + 10.0, 35.0], 100.0, 0.0)];
        let lap = |x: f64| solve(|_, _| 102.0, &Design::new(&two(x), RULES).unwrap(), None, Some(1e4)).unwrap().overlap.len();
        assert_eq!((lap(20.0), lap(19.0)), (0, 1));
    }

    /// En ucuz taşıma, kaba kuvvetle aranan en iyi çözümle aynı.
    #[test]
    fn haul_is_the_cheapest() {
        let p = |v: f64, x: f64, y: f64| Pile { volume: v, at: [x, y] };
        let pads =
            [[p(30.0, 0.0, 0.0), p(0.0, 0.0, 0.0)], [p(20.0, 50.0, 10.0), p(10.0, 60.0, 0.0)], [p(0.0, 0.0, 0.0), p(25.0, 30.0, 40.0)]];
        let gate = [0.0, 80.0];
        let moves = haul(&pads, gate);
        let total: f64 = moves.iter().map(|m| m.volume * m.length).sum();
        // iki kaynak, iki dolgu ve döküm (15): serbestlik 2; birer m³ adımla hepsi denenir
        let (a, b) = ([pads[0][0].at, pads[1][0].at], [pads[1][1].at, pads[2][1].at, gate]);
        let mut best = f64::INFINITY;
        for x in 0..=10 {
            for y in 0..=25 {
                let first = [x as f64, y as f64, 30.0 - (x + y) as f64];
                let second = [10.0 - first[0], 25.0 - first[1], 15.0 - first[2]];
                if first[2] >= 0.0 && second[2] >= 0.0 {
                    best = best.min((0..3).map(|j| first[j] * dist(a[0], b[j]) + second[j] * dist(a[1], b[j])).sum());
                }
            }
        }
        near(total, best, 1e-9);
        // eksik malzeme kapıdan gelir
        let need = haul(&[[p(0.0, 0.0, 0.0), p(40.0, 0.0, 0.0)]], gate);
        assert_eq!((need.len(), need[0].from, need[0].to, need[0].length), (1, None, Some(0), 80.0));
    }

    #[test]
    fn trucks_and_days() {
        let f = Fleet { excavators: 2.0, rate: 80.0, hours: 8.0, capacity: 15.0, swell: 1.25, fixed: 6.0, speed: 15.0 };
        let g = Grading { cut: 2560.0, fill: 1000.0, ..Default::default() };
        let m = |to, volume, length| Move { from: Some(0), to, volume, length, line: [[0.0; 2]; 2] };
        let w = work(&f, &g, &[m(Some(1), 1000.0, 100.0), m(None, 1560.0, 356.410_256_410_256_4)]);
        // ortalama 256,25 m → 6 + 2·256,25/250 = 8,05 dk; 160 m³/sa · 1,25 = 200 gevşek; kamyon 15·60/8,05 = 111,8 → 2
        assert_eq!((w.daily, w.days, w.trips, w.average, w.trucks), (1280.0, 2.0, [84.0, 130.0], 100.0, 2.0));
        near(w.cycle, 8.05, 1e-9);
    }
}
