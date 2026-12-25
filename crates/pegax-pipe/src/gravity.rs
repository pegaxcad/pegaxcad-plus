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
    /// altından geçilecek hatlar: (boya oran, borunun dış tepesinin çıkabileceği en yüksek kot)
    pub under: Vec<[f64; 2]>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Manhole {
    pub ground: f64,
    /// bacadan çıkan borunun elle verilmiş akar kotu
    pub invert: Option<f64>,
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
    /// dış çapın iç çapa oranı; örtü dış tepeden ölçülür
    pub outer: f64,
    /// bacada düşü, m
    pub drop: f64,
}
/// Boru cidarı, m.
pub fn wall(d: f64, outer: f64) -> f64 {
    d * (outer - 1.0) / 2.0
}
/// Yuvarlanmış elle kotun örtüyü ve açıklığı bozmuş sayılmadığı pay, m.
const SLACK: f64 = 0.005;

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
    /// elle verilen kotta örtü yetmiyor
    pub cover: bool,
    /// altından geçtiği hatla arasındaki açıklık yetmiyor
    pub clash: bool,
    /// çıkış akar kotu, gelen borununkinden yüksek
    pub step: bool,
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
    /// en az örtü, m
    pub cover: f64,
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
        let turned = |[t, z]: &[f64; 2]| [if back { 1.0 - t } else { *t }, *z];
        let under: Vec<[f64; 2]> = r.under.iter().map(turned).collect();
        let line = Line {
            length: r.length,
            top: nodes[from].ground - rules.cover,
            end: nodes[to].ground - rules.cover,
            low: low.iter().chain(&under).copied().collect(),
            given: r.slope,
            fixed: nodes[from].invert.filter(|_| main),
        };
        let mut p = size(q, &line, &i, r.d, rules);
        (p.from, p.to, p.back, p.time, p.fed) = (from, to, back, i.time, i.d > 0.0);
        let crown = |t: f64| p.up - p.slope * t * r.length + p.d + wall(p.d, rules.outer);
        let ends = [[0.0, line.top], [1.0, line.end]];
        p.cover = low.iter().chain(&ends).map(|[t, z]| z + rules.cover - crown(*t)).fold(f64::INFINITY, f64::min);
        p.flags.cover = p.cover < rules.cover - SLACK;
        p.flags.clash = under.iter().any(|[t, z]| crown(*t) > z + SLACK);
        p.flags.step = main && p.up > i.invert + 1e-6;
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
    /// baştaki akar kotu elle verilmiş
    fixed: Option<f64>,
}
impl Line {
    /// (iç tepe kotu, eğim): örtüyü her noktada sağlayan en sığ yerleşim. `w`: cidar. Yukarıdan boru geliyorsa bacada gereksiz şüt
    /// yapılmaz: boru gelenin hizasından başlar, gerektiği kadar dikleşir; en büyük eğim de yetmezse başı düşürülür.
    fn lay(&self, start: f64, [least, most]: [f64; 2], w: f64) -> [f64; 2] {
        let l = self.length;
        let (top, end) = (self.top - w, self.end - w);
        let mut z = start.min(top);
        if start.is_finite() && self.given.is_none() {
            let [z, s] = self.from(z, least, w);
            if s <= most {
                return [z, s];
            }
            return [self.low.iter().map(|[t, g]| g - w + most * t * l).fold(z.min(end + most * l), f64::min), most];
        }
        let grade = |z: f64| self.given.unwrap_or(((z - end) / l).max(least));
        let over = |z: f64, s: f64| self.low.iter().map(|[t, g]| z - s * t * l - (g - w)).fold(z - s * l - end, f64::max).max(0.0);
        for _ in 0..50 {
            let s = grade(z);
            let d = if s > most && self.given.is_none() { z - end - most * l } else { over(z, s) };
            if d < 1e-9 {
                break;
            }
            z -= d;
        }
        let s = grade(z).min(if self.given.is_none() { most } else { f64::INFINITY });
        [z - over(z, s), s]
    }
    /// Verilen tepeden (`z`) başlayınca örtüyü sağlayan en küçük eğim.
    fn from(&self, z: f64, least: f64, w: f64) -> [f64; 2] {
        let l = self.length;
        let need = |t: f64, g: f64| if t > 1e-9 { (z - (g - w)) / (t * l) } else { least };
        let s = self.given.unwrap_or_else(|| self.low.iter().map(|[t, g]| need(*t, *g)).fold(need(1.0, self.end), f64::max).max(least));
        [z, s]
    }
}

fn size(q: f64, line: &Line, i: &Inflow, given: Option<f64>, rules: &Rules) -> Pipe {
    let limits = |d: f64| rules.slopes.unwrap_or_else(|| slopes(d));
    let lay = |d: f64| {
        let [least, most] = limits(d);
        let w = wall(d, rules.outer);
        if let Some(z) = line.fixed {
            return line.from(z + d, least, w);
        }
        // tepeler eşlenir; akar, gelen akarın üstünde kalmaz
        let start = i.crown.min(i.invert + d) - rules.drop;
        let [z, s] = line.lay(start, [least, most], w);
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
        line.lay(start, [least.min(a), a.max(least)], w)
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
        ..Flags::default()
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

/// Hendeğin ölçüleri, m; kesiti dikdörtgendir.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trench {
    /// boru dışının iki yanında çalışma payı
    pub side: f64,
    /// en az taban genişliği
    pub width: f64,
    /// borunun altında ve üstünde kum
    pub bed: f64,
    pub sand: f64,
    /// bundan derindeki kazı yumuşak kaya sayılır; 0: ayrılmaz
    pub rock: f64,
    /// bundan derin hendek iki yüzünden iksalanır
    pub shore: f64,
    /// kaplamanın hendekten fazla kırılan eni
    pub paving: f64,
    /// dış çapın iç çapa oranı
    pub outer: f64,
}
/// Bir borunun ya da şebekenin metrajı, m³ ve m².
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Works {
    pub cut: f64,
    pub soil: f64,
    pub rock: f64,
    pub sand: f64,
    pub fill: f64,
    pub shore: f64,
    pub paving: f64,
    /// borunun dış hacmi
    pub bore: f64,
}
impl std::iter::Sum for Works {
    fn sum<I: Iterator<Item = Works>>(all: I) -> Works {
        all.fold(Works::default(), |a, b| Works {
            cut: a.cut + b.cut,
            soil: a.soil + b.soil,
            rock: a.rock + b.rock,
            sand: a.sand + b.sand,
            fill: a.fill + b.fill,
            shore: a.shore + b.shore,
            paving: a.paving + b.paving,
            bore: a.bore + b.bore,
        })
    }
}
impl Trench {
    pub fn breadth(&self, d: f64) -> f64 {
        (d * self.outer + 2.0 * self.side).max(self.width)
    }
    /// `depth`: (uzaklık, hendek derinliği) noktaları; arası doğrusaldır, integral kesindir.
    pub fn works(&self, d: f64, depth: &[[f64; 2]]) -> Works {
        let (o, b) = (d * self.outer, self.breadth(d));
        let layer = self.bed + o + self.sand;
        let mut w = Works::default();
        let mut long = 0.0;
        for v in depth.windows(2) {
            let ([x0, h0], [x1, h1]) = (v[0], v[1]);
            long += x1 - x0;
            // derinliğin eşik geçtiği yerlerde bölünür
            let mut cuts = vec![0.0, 1.0];
            cuts.extend([0.0, self.rock, self.shore, layer].iter().map(|k| (k - h0) / (h1 - h0)).filter(|t| *t > 0.0 && *t < 1.0));
            cuts.sort_by(f64::total_cmp);
            for c in cuts.windows(2) {
                let h = (h0 + (h1 - h0) * (c[0] + c[1]) / 2.0).max(0.0);
                let l = (c[1] - c[0]) * (x1 - x0);
                w.cut += b * h * l;
                w.rock += if self.rock > 0.0 { b * (h - self.rock).max(0.0) * l } else { 0.0 };
                w.sand += b * h.min(layer) * l;
                w.shore += if h > self.shore { 2.0 * h * l } else { 0.0 };
            }
        }
        w.soil = w.cut - w.rock;
        w.bore = std::f64::consts::PI * o * o / 4.0 * long;
        w.fill = (w.cut - w.sand).max(0.0);
        w.sand = (w.sand - w.bore).max(0.0);
        w.paving = (b + self.paving) * long;
        w
    }
}

/// Borunun hendeği; derinlik boru yatağının altına kadardır.
pub fn trench(p: &Pipe, r: &Reach, nodes: &[Manhole], t: &Trench) -> Works {
    let mut g: Vec<[f64; 2]> = vec![[0.0, nodes[r.a].ground], [1.0, nodes[r.b].ground]];
    g.splice(1..1, r.ground.iter().copied());
    let invert = |t: f64| p.up - p.slope * r.length * if p.back { 1.0 - t } else { t };
    let foot = wall(p.d, t.outer) + t.bed;
    let depth: Vec<[f64; 2]> = g.iter().map(|[k, z]| [k * r.length, z - invert(*k) + foot]).collect();
    t.works(p.d, &depth)
}
