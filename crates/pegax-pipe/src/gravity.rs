//! Serbest yüzeyli şebeke: suyun yolu, debiler, çap, eğim ve akar kotları.

use crate::flow::{fill, full_flow, full_velocity, rational, ratios, Rain};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Bacalar arası boru; `a`, `b` düğüm sırası.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reach {
    pub a: usize,
    pub b: usize,
    pub length: f64,
    /// a'dan b'ye ara noktalar: (boya oran, zemin kotu)
    pub ground: Vec<[f64; 2]>,
    /// boru boyunca katılan debi, m³/s
    pub q: f64,
    /// boruya gelen yağmur alanı, C·ha
    pub ca: f64,
    /// verilmiş çap ve eğim
    pub d: Option<f64>,
    pub slope: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Manhole {
    pub ground: f64,
    /// bacada katılan debi, m³/s
    pub q: f64,
}

/// Çapa göre en küçük ve en büyük eğim (Ek-1, 1.3.2.3.2).
pub fn slopes(d: f64) -> [f64; 2] {
    match d {
        _ if d < 0.35 => [1.0 / 300.0, 1.0 / 15.0],
        _ if d <= 0.6 => [1.0 / 500.0, 1.0 / 25.0],
        _ if d <= 1.0 => [1.0 / 1000.0, 1.0 / 50.0],
        _ => [1.0 / 3000.0, 1.0 / 75.0],
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    /// iç çaplar, m, artan
    pub sizes: Vec<f64>,
    /// en büyük doluluk, h/D
    pub fill: f64,
    /// en küçük ve en büyük hız, m/s
    pub speed: [f64; 2],
    /// borunun üstündeki en az örtü, m
    pub cover: f64,
    /// en büyük kanal derinliği (zeminden akara), m
    pub depth: f64,
    /// Manning katsayısı
    pub n: f64,
    /// eğim sınırları; yoksa çapa göre [`slopes`]
    pub slopes: Option<[f64; 2]>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    /// debi, izin verilen doluluğa sığmıyor
    pub over: bool,
    pub slow: bool,
    pub fast: bool,
    /// su derinliği 2 cm'nin altında
    pub shallow: bool,
    pub deep: bool,
    /// eğim sınırların dışında (elle verilmiş)
    pub slope: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pipe {
    /// akış yönünde
    pub from: usize,
    pub to: usize,
    /// boru `Reach` yönünün tersine akıyor
    pub back: bool,
    pub d: f64,
    pub slope: f64,
    /// akar kotları: başta ve sonda
    pub up: f64,
    pub down: f64,
    pub q: f64,
    /// h/D; sığmıyorsa 1
    pub fill: f64,
    pub v: f64,
    pub q_full: f64,
    pub v_full: f64,
    /// yağış süresi (boru başına ulaşma), dakika
    pub time: f64,
    /// başındaki bacada kendisine su gelen borular var
    pub fed: bool,
    pub flags: Flags,
}

/// Akış yönleri: `next[düğüm]` suyun gittiği boru. Halkadaki fazla boru, yüksek ucunda başlayan kol olur.
#[derive(Clone, Debug, PartialEq)]
pub struct Routes {
    pub back: Vec<bool>,
    pub next: Vec<Option<usize>>,
    pub outlets: Vec<usize>,
    /// hesap sırası: her boru, kendisine su getirenlerden sonra
    pub order: Vec<usize>,
}
/// Zemine karşı çıkışın bedeli: 1 m çıkış, bu kadar m boya bedeldir.
const CLIMB: f64 = 50.0;

/// `outlets` verilmeyen parçada çıkış, en alçak uç bacadır (uç yoksa en alçak baca).
pub fn routes(nodes: &[Manhole], reaches: &[Reach], outlets: &[usize]) -> Routes {
    let n = nodes.len();
    let mut near = vec![vec![]; n];
    for (k, r) in reaches.iter().enumerate() {
        near[r.a].push((k, r.b));
        near[r.b].push((k, r.a));
    }
    let mut outlets: Vec<usize> = outlets.iter().copied().filter(|o| *o < n).collect();
    let mut seen = vec![false; n];
    let flood = |start: usize, seen: &mut Vec<bool>| {
        let (mut stack, mut part) = (vec![start], vec![]);
        while let Some(i) = stack.pop() {
            if !std::mem::replace(&mut seen[i], true) {
                part.push(i);
                stack.extend(near[i].iter().map(|v| v.1));
            }
        }
        part
    };
    outlets.iter().for_each(|o| drop(flood(*o, &mut seen)));
    for i in 0..n {
        if !seen[i] && !near[i].is_empty() {
            let part = flood(i, &mut seen);
            let low = part.into_iter().min_by(|a, b| {
                (near[*a].len() > 1).cmp(&(near[*b].len() > 1)).then(nodes[*a].ground.total_cmp(&nodes[*b].ground)).then(a.cmp(b))
            });
            outlets.extend(low);
        }
    }
    // çıkıştan geriye en kısa yollar
    let (mut dist, mut next) = (vec![f64::INFINITY; n], vec![None; n]);
    let key = |d: f64| (d * 1e6) as u64;
    let mut heap = BinaryHeap::new();
    for &o in &outlets {
        dist[o] = 0.0;
        heap.push(Reverse((0, o)));
    }
    while let Some(Reverse((d, v))) = heap.pop() {
        if d != key(dist[v]) {
            continue;
        }
        for &(k, u) in &near[v] {
            let t = dist[v] + reaches[k].length + CLIMB * (nodes[v].ground - nodes[u].ground).max(0.0);
            if t < dist[u] {
                (dist[u], next[u]) = (t, Some(k));
                heap.push(Reverse((key(t), u)));
            }
        }
    }
    let tree = |k: usize| [reaches[k].a, reaches[k].b].into_iter().find(|i| next[*i] == Some(k));
    let from = |k: usize| {
        let r = &reaches[k];
        tree(k).unwrap_or(if nodes[r.a].ground >= nodes[r.b].ground { r.a } else { r.b })
    };
    let back: Vec<bool> = (0..reaches.len()).map(|k| from(k) != reaches[k].a).collect();
    let mut order: Vec<usize> = (0..reaches.len()).collect();
    order.sort_by(|a, b| {
        let at = |k: usize| tree(k).map_or(f64::INFINITY, |i| dist[i]);
        at(*b).total_cmp(&at(*a)).then(a.cmp(b))
    });
    Routes { back, next, outlets, order }
}

/// Düğüme gelen boruların toplamı.
#[derive(Clone, Copy, Debug)]
struct Inflow {
    q: f64,
    ca: f64,
    time: f64,
    /// gelen boruların en büyük debisi ve çapı, en alçak üst kotu (tepe) ve akarı
    most: f64,
    d: f64,
    crown: f64,
    invert: f64,
}

/// Boruları memba tarafından başlayarak boyutlandırır. Çap akış yönünde küçülmez, tepeler eşlenir, eğim olabildiğince zemine
/// uyar. `rain`: yağış ve başlangıç süresi (dakika); verilirse `ca` alanlarının debisi rasyonel yöntemle eklenir.
pub fn design(nodes: &[Manhole], reaches: &[Reach], routes: &Routes, rules: &Rules, rain: Option<(&Rain, f64)>) -> Vec<Pipe> {
    let entry = rain.map_or(0.0, |r| r.1);
    let none = Inflow { q: 0.0, ca: 0.0, time: entry, most: 0.0, d: 0.0, crown: f64::INFINITY, invert: f64::INFINITY };
    let mut into = vec![none; nodes.len()];
    let mut out = vec![Pipe::default(); reaches.len()];
    for &k in &routes.order {
        let (r, back) = (&reaches[k], routes.back[k]);
        let (from, to) = if back { (r.b, r.a) } else { (r.a, r.b) };
        // halkadan ayrılan kol bacadaki suyu almaz
        let main = routes.next[from] == Some(k);
        let i = if main { into[from] } else { none };
        let own = if main { nodes[from].q } else { 0.0 };
        let (base, ca) = (i.q + own + r.q, i.ca + r.ca);
        let storm = rain.map_or(0.0, |(rain, _)| rational(ca, rain.intensity(i.time)));
        // yoğun küçük alanın debisi, seyrelen yağışla aşağıda azalmaz
        let q = (base + storm).max(i.most);
        let low: Vec<[f64; 2]> = r.ground.iter().map(|[t, z]| [if back { 1.0 - t } else { *t }, z - rules.cover]).collect();
        let line =
            Line { length: r.length, top: nodes[from].ground - rules.cover, end: nodes[to].ground - rules.cover, low, given: r.slope };
        let mut p = size(q, &line, &i, r.d, rules);
        (p.from, p.to, p.back, p.time, p.fed) = (from, to, back, i.time, i.d > 0.0);
        p.flags.deep = nodes[from].ground - p.up > rules.depth || nodes[to].ground - p.down > rules.depth;
        let t = i.time + if p.v > 0.0 { r.length / p.v / 60.0 } else { 0.0 };
        let o = &mut into[to];
        *o = Inflow {
            q: o.q + base,
            ca: o.ca + ca,
            time: o.time.max(t),
            most: o.most.max(q),
            d: o.d.max(p.d),
            crown: o.crown.min(p.down + p.d),
            invert: o.invert.min(p.down),
        };
        out[k] = p;
    }
    out
}

/// Borunun geçeceği yer; kotlar borunun tepesi içindir.
struct Line {
    length: f64,
    top: f64,
    end: f64,
    low: Vec<[f64; 2]>,
    given: Option<f64>,
}
impl Line {
    /// (tepe kotu, eğim): örtüyü her noktada sağlayan en sığ yerleşim.
    fn lay(&self, start: f64, [least, most]: [f64; 2]) -> [f64; 2] {
        let l = self.length;
        let mut z = start.min(self.top);
        let grade = |z: f64| self.given.unwrap_or(((z - self.end) / l).max(least));
        let over = |z: f64, s: f64| self.low.iter().map(|[t, g]| z - s * t * l - g).fold(z - s * l - self.end, f64::max).max(0.0);
        for _ in 0..50 {
            let s = grade(z);
            let d = if s > most && self.given.is_none() { z - self.end - most * l } else { over(z, s) };
            if d < 1e-9 {
                break;
            }
            z -= d;
        }
        let s = grade(z).min(if self.given.is_none() { most } else { f64::INFINITY });
        [z - over(z, s), s]
    }
}

fn size(q: f64, line: &Line, i: &Inflow, given: Option<f64>, rules: &Rules) -> Pipe {
    let limits = |d: f64| rules.slopes.unwrap_or_else(|| slopes(d));
    let lay = |d: f64| {
        // tepeler eşlenir; akar, gelen akarın üstünde kalmaz
        let start = i.crown.min(i.invert + d);
        let [least, most] = limits(d);
        let [z, s] = line.lay(start, [least, most]);
        let speed = |s: f64| velocity(q, d, s, rules.n);
        if line.given.is_some() || speed(s) <= rules.speed[1] {
            return [z, s];
        }
        // hız sınırını aşmayan en büyük eğim
        let (mut a, mut b) = (0.0, s);
        for _ in 0..60 {
            let m = (a + b) / 2.0;
            if speed(m) > rules.speed[1] {
                b = m;
            } else {
                a = m;
            }
        }
        line.lay(start, [least.min(a), a.max(least)])
    };
    let fits = |d: f64, s: f64| q <= ratios(rules.fill)[0] * full_flow(d, s, rules.n) * (1.0 + 1e-9);
    let mut choice = given.map(|d| (d, lay(d)));
    for &d in rules.sizes.iter().filter(|d| **d >= i.d - 1e-9) {
        if given.is_some() {
            break;
        }
        let l = lay(d);
        choice = Some((d, l));
        if fits(d, l[1]) {
            break;
        }
    }
    let (d, [top, s]) = choice.unwrap_or_else(|| {
        let d = i.d.max(rules.sizes.last().copied().unwrap_or(0.3));
        (d, lay(d))
    });
    let up = top - d;
    let h = fill(q, d, s, rules.n);
    let v = velocity(q, d, s, rules.n);
    let [least, most] = limits(d);
    let flags = Flags {
        over: !fits(d, s),
        slow: q > 0.0 && v < rules.speed[0] - 1e-9,
        fast: v > rules.speed[1] * (1.0 + 1e-9),
        shallow: q > 0.0 && h.is_some_and(|h| h * d < 0.02),
        deep: false,
        slope: s < least * (1.0 - 1e-9) || s > most * (1.0 + 1e-9),
    };
    let full = [full_flow(d, s, rules.n), full_velocity(d, s, rules.n)];
    Pipe {
        d,
        slope: s,
        up,
        down: up - s * line.length,
        q,
        fill: h.unwrap_or(1.0),
        v,
        q_full: full[0],
        v_full: full[1],
        flags,
        ..Default::default()
    }
}
/// Akış hızı; sığmayan debide dolu kesit hızı.
fn velocity(q: f64, d: f64, s: f64, n: f64) -> f64 {
    match fill(q, d, s, n) {
        Some(h) => ratios(h)[1] * full_velocity(d, s, n),
        None => q / (std::f64::consts::PI * d * d / 4.0),
    }
}

/// Hendek: iki yanda `side`, altta `bed` m; kesit dikdörtgendir. [kazı hacmi, boru hacmi]
pub fn trench(p: &Pipe, r: &Reach, nodes: &[Manhole], side: f64, bed: f64) -> [f64; 2] {
    let mut g: Vec<[f64; 2]> = vec![[0.0, nodes[r.a].ground], [1.0, nodes[r.b].ground]];
    g.splice(1..1, r.ground.iter().copied());
    let invert = |t: f64| p.up - p.slope * r.length * if p.back { 1.0 - t } else { t };
    let depth = |[t, z]: [f64; 2]| (z - invert(t) + bed).max(0.0);
    let area: f64 = g.windows(2).map(|w| (depth(w[0]) + depth(w[1])) / 2.0 * (w[1][0] - w[0][0]) * r.length).sum();
    [area * (p.d + 2.0 * side), std::f64::consts::PI * p.d * p.d / 4.0 * r.length]
}
