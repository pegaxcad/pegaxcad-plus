//! Düzenlenebilir yüzey: noktalardan oluşturma, kalite denetimi, düzeltme. Şartname: `SurfaceCore.kt` › `Surf`, `SurfaceOps`.

use crate::delaunay::Delaunay;
use crate::{java_round, Builder, TinModel};
use pegax_geom::math::{acos, hypot};
use pegax_geom::triangulate::ear_clip;
use std::collections::{HashMap, HashSet, VecDeque};
use std::f64::consts::PI;

/// Koordinatlar dünya koordinatıdır. Bütün üçgenler saat yönünün tersinedir.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
    pub tri: Vec<[u32; 3]>,
    /// üçgenin katmanı ([`layers`](Self::layers) içinde)
    pub tri_layer: Vec<u32>,
    pub layers: Vec<String>,
}

/// Kenar → en çok iki yarım kenar (üçgen·3 + kenar sırası).
type EdgeMap = HashMap<(u32, u32), (usize, Option<usize>)>;

impl Surface {
    pub fn new(x: Vec<f64>, y: Vec<f64>, z: Vec<f64>, tri: Vec<[u32; 3]>, tri_layer: Vec<u32>, layers: Vec<String>) -> Surface {
        let mut s = Surface { x, y, z, tri, tri_layer, layers };
        for t in 0..s.tri.len() {
            if s.area2(t) < 0.0 {
                s.tri[t].swap(1, 2);
            }
        }
        s
    }

    fn corners(&self, t: usize) -> [usize; 3] {
        self.tri[t].map(|v| v as usize)
    }
    fn xy(&self, v: usize) -> [f64; 2] {
        [self.x[v], self.y[v]]
    }
    /// Yarım kenarın köşeleri.
    fn side(&self, e: usize) -> [u32; 2] {
        [self.tri[e / 3][e % 3], self.tri[e / 3][(e % 3 + 1) % 3]]
    }
    fn side_len(&self, a: u32, b: u32) -> f64 {
        hypot(self.x[b as usize] - self.x[a as usize], self.y[b as usize] - self.y[a as usize])
    }
    /// İşaretli alanın iki katı (plan).
    pub fn area2(&self, t: usize) -> f64 {
        let [a, b, c] = self.corners(t).map(|v| self.xy(v));
        (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
    }
    pub fn plan_area(&self) -> f64 {
        (0..self.tri.len()).fold(0.0, |s, t| s + self.area2(t).abs() / 2.0)
    }

    /// Yalnız seçilen üçgenler; kullanılmayan köşeler atılır.
    pub fn keep(&self, mut f: impl FnMut(usize) -> bool) -> Surface {
        let mut map = vec![u32::MAX; self.x.len()];
        let mut s = Surface { layers: self.layers.clone(), ..Default::default() };
        for t in (0..self.tri.len()).filter(|t| f(*t)) {
            let tri = self.corners(t).map(|v| {
                if map[v] == u32::MAX {
                    map[v] = s.x.len() as u32;
                    s.x.push(self.x[v]);
                    s.y.push(self.y[v]);
                    s.z.push(self.z[v]);
                }
                map[v]
            });
            s.tri.push(tri);
            s.tri_layer.push(self.tri_layer[t]);
        }
        s
    }

    fn edge_map(&self) -> EdgeMap {
        let mut m = EdgeMap::with_capacity(self.tri.len() * 3 / 2 + 3);
        for e in 0..3 * self.tri.len() {
            let [a, b] = self.side(e);
            m.entry((a.min(b), a.max(b))).and_modify(|p| p.1 = p.1.or(Some(e))).or_insert((e, None));
        }
        m
    }

    /// Üçgenleri köşelerinin yerine (x, y) göre dizer. Üçgenleyicinin yazdığı sıra, ekleme sırasındaki kenar çevirmelerine bağlıdır:
    /// bir nokta oynayınca uzaktaki üçgenler de yer değiştirirdi.
    pub fn ordered(mut self) -> Surface {
        let mut by: Vec<u32> = (0..self.x.len() as u32).collect();
        let at = |v: u32| (self.x[v as usize], self.y[v as usize]);
        by.sort_unstable_by(|a, b| at(*a).0.total_cmp(&at(*b).0).then(at(*a).1.total_cmp(&at(*b).1)).then(a.cmp(b)));
        let mut rank = vec![0; by.len()];
        by.iter().enumerate().for_each(|(k, v)| rank[*v as usize] = k as u32);
        let first = |t: &[u32; 3]| (0..3).min_by_key(|k| rank[t[*k] as usize]).unwrap_or(0);
        let turned = |t: &[u32; 3]| [0, 1, 2].map(|k| rank[t[(first(t) + k) % 3] as usize]);
        let mut list: Vec<([u32; 3], u32)> = self.tri.iter().map(turned).zip(self.tri_layer.iter().copied()).collect();
        list.sort_unstable();
        (self.tri, self.tri_layer) = list.into_iter().map(|(t, l)| (t.map(|k| by[k as usize]), l)).unzip();
        self
    }

    /// Hesap modeli; sınırı aşarsa ya da bütün kotlar sıfırsa `None`.
    pub fn to_tin(&self) -> Option<TinModel> {
        let mut b = Builder::default();
        for t in 0..self.tri.len() {
            b.add(self.corners(t).map(|v| [self.x[v], self.y[v], self.z[v]]), self.tri_layer[t]).ok()?;
        }
        b.build()
    }

    /// Modelin seçilen katmanlarından yüzey. `name`: çizim katmanının adı.
    pub fn from_tin(t: &TinModel, keep: impl Fn(u32) -> bool, name: impl Fn(u32) -> String) -> Surface {
        let mut s = Surface::default();
        let mut map = vec![u32::MAX; t.x.len()];
        let mut used: Vec<u32> = vec![];
        for k in (0..t.triangle_count()).filter(|k| keep(t.tri_layer[*k])) {
            let tri = t.corners(k).map(|v| {
                if map[v] == u32::MAX {
                    map[v] = s.x.len() as u32;
                    let [x, y, z] = t.world(v);
                    s.x.push(x);
                    s.y.push(y);
                    s.z.push(z);
                }
                map[v]
            });
            s.tri.push(tri);
            let l = t.tri_layer[k];
            let at = used.iter().position(|u| *u == l).unwrap_or_else(|| {
                used.push(l);
                used.len() - 1
            });
            s.tri_layer.push(at as u32);
        }
        let layers = used.into_iter().map(name).collect();
        Surface::new(s.x, s.y, s.z, s.tri, s.tri_layer, layers)
    }
}

/// [`build`] sonucu.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Built {
    /// 3'ten az nokta ya da hepsi doğrusalsa `None`
    pub surface: Option<Surface>,
    /// tekleştirilmiş nokta sayısı
    pub used: usize,
    /// aynı yerde farklı kotlu, ayıklanan nokta
    pub duplicates: usize,
    pub failed_breaklines: usize,
    /// sınır ve uzun kenar budamasıyla atılan üçgen
    pub removed: usize,
}

/// Noktalardan yüzey. Aynı yerdeki (1 mm) noktalardan ilki kalır; `breaks`: kırıklık hattı olan nokta çiftleri (girdi
/// sırası); `boundary`: sınır çokgeni; `max_edge` > 0: dıştaki daha uzun kenarlı üçgenler budanır.
pub fn build(points: &[[f64; 3]], breaks: &[[usize; 2]], boundary: Option<&[[f64; 2]]>, max_edge: f64, layer: &str) -> Built {
    let mut index: HashMap<i64, usize> = HashMap::with_capacity(points.len());
    let (mut x, mut y, mut z) = (vec![], vec![], vec![]);
    let mut out = Built::default();
    let map: Vec<Option<usize>> = points
        .iter()
        .map(|p| {
            if !p.iter().all(|v| v.is_finite()) {
                return None;
            }
            let key = java_round(p[0] * 1000.0).wrapping_mul(1_000_003) ^ java_round(p[1] * 1000.0);
            let at = *index.entry(key).or_insert(x.len());
            if at == x.len() {
                x.push(p[0]);
                y.push(p[1]);
                z.push(p[2]);
            } else if (z[at] - p[2]).abs() > 0.0005 {
                out.duplicates += 1;
            }
            Some(at)
        })
        .collect();
    out.used = x.len();
    let mut d = Delaunay::new(&x, &y);
    if d.tri.is_empty() {
        return out;
    }
    let at = |i: usize| map.get(i).copied().flatten();
    let edges: Vec<[usize; 2]> = breaks.iter().filter_map(|[a, b]| Some([at(*a)?, at(*b)?])).filter(|[a, b]| a != b).collect();
    out.failed_breaklines = d.constrain(&edges);
    let tri: Vec<[u32; 3]> = d.tri.chunks_exact(3).map(|t| [t[0] as u32, t[1] as u32, t[2] as u32]).collect();
    let layers = vec![0; tri.len()];
    let mut s = Surface::new(x, y, z, tri, layers, vec![layer.to_owned()]);
    // gerçek koordinatta sıfır alanlı (doğrusal) üçgenler atılır
    if (0..s.tri.len()).any(|t| s.area2(t).abs() <= 1e-9) {
        s = s.keep(|t| s.area2(t).abs() > 1e-9);
    }
    let before = s.tri.len();
    if let Some(p) = boundary.filter(|p| p.len() >= 3) {
        s = s.keep(|t| {
            let [a, b, c] = s.corners(t);
            in_polygon(p, (s.x[a] + s.x[b] + s.x[c]) / 3.0, (s.y[a] + s.y[b] + s.y[c]) / 3.0)
        });
    }
    if max_edge > 0.0 {
        s = trim(&s, max_edge);
    }
    out.removed = before - s.tri.len();
    out.surface = Some(s);
    out
}

/// Dış sınırdan içeri: dışa bakan kenarı `max_edge`'den uzun üçgenler, yenileri açığa çıktıkça budanır.
pub fn trim(s: &Surface, max_edge: f64) -> Surface {
    let edges = s.edge_map();
    let other = |e: usize| {
        let [a, b] = s.side(e);
        let p = edges[&(a.min(b), a.max(b))];
        if p.0 == e {
            p.1
        } else {
            Some(p.0)
        }
    };
    let mut alive = vec![true; s.tri.len()];
    let mut queue: VecDeque<usize> = (0..3 * s.tri.len()).filter(|e| other(*e).is_none()).collect();
    while let Some(e) = queue.pop_front() {
        let [a, b] = s.side(e);
        if !alive[e / 3] || s.side_len(a, b) <= max_edge {
            continue;
        }
        alive[e / 3] = false;
        let t = e - e % 3;
        queue.extend((t..t + 3).filter_map(other).filter(|o| alive[o / 3]));
    }
    s.keep(|t| alive[t])
}

/// Kalite raporu; listeler üçgen (sivri noktada köşe) sıralarıdır, küçükten büyüğe.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quality {
    /// dış sınırdaki kenarı, kenar uzunluğu medyanının `long_factor` katından uzun
    pub long_edge: Vec<usize>,
    /// en küçük açısı `min_angle_deg`'den küçük
    pub thin: Vec<usize>,
    /// kotu bütün komşularından yüksek ya da alçak ve ortalamalarından çok ayrı köşe
    pub spikes: Vec<usize>,
    /// eğimi %300'den büyük
    pub steep: Vec<usize>,
    /// üç köşesi aynı kotta
    pub flat: Vec<usize>,
}

pub const LONG_FACTOR: f64 = 6.0;
pub const MIN_ANGLE_DEG: f64 = 3.0;

pub fn inspect(s: &Surface, long_factor: f64, min_angle_deg: f64) -> Quality {
    let mut q = Quality::default();
    let edges = s.edge_map();
    let mut lens: Vec<f64> = edges.keys().map(|(a, b)| s.side_len(*a, *b)).collect();
    lens.sort_unstable_by(f64::total_cmp);
    let median = lens.get(lens.len() / 2).copied().unwrap_or(0.0);
    let outer = edges.iter().filter(|(k, p)| p.1.is_none() && s.side_len(k.0, k.1) > median * long_factor);
    q.long_edge = outer.map(|(_, p)| p.0 / 3).collect();
    q.long_edge.sort_unstable();
    q.long_edge.dedup();

    let min_angle = pegax_geom::math::to_radians(min_angle_deg);
    for t in 0..s.tri.len() {
        let [i, j, l] = s.corners(t);
        let len = |p: usize, q: usize| hypot(s.x[p] - s.x[q], s.y[p] - s.y[q]);
        let (a, b, c) = (len(j, l), len(i, l), len(i, j));
        if a > 0.0 && b > 0.0 && c > 0.0 {
            let aa = acos(((b * b + c * c - a * a) / (2.0 * b * c)).clamp(-1.0, 1.0));
            let ab = acos(((a * a + c * c - b * b) / (2.0 * a * c)).clamp(-1.0, 1.0));
            if aa.min(ab.min(PI - aa - ab)) < min_angle {
                q.thin.push(t);
            }
        }
        if gradient(s, t).is_some_and(|g| hypot(g[0], g[1]) > 3.0) {
            q.steep.push(t);
        }
        if (s.z[i] - s.z[j]).abs() < 1e-6 && (s.z[i] - s.z[l]).abs() < 1e-6 {
            q.flat.push(t);
        }
    }
    // sivri nokta: komşu ortalamasından sapma; ölçek, bütün sapmaların medyanından (gürbüz standart sapma)
    let n = s.x.len();
    let (mut residual, mut extreme) = (vec![0.0; n], vec![false; n]);
    for (v, near) in neighbors(s).iter().enumerate().filter(|n| !n.1.is_empty()) {
        let sum = near.iter().fold(0.0, |sum, w| sum + s.z[*w as usize]);
        residual[v] = s.z[v] - sum / near.len() as f64;
        extreme[v] = near.iter().all(|w| s.z[*w as usize] < s.z[v]) || near.iter().all(|w| s.z[*w as usize] > s.z[v]);
    }
    let mut sorted: Vec<f64> = residual.iter().map(|r| r.abs()).collect();
    sorted.sort_unstable_by(f64::total_cmp);
    let limit = (6.0 * (1.4826 * sorted.get(n / 2).copied().unwrap_or(0.0))).max(0.3);
    q.spikes = (0..n).filter(|v| extreme[*v] && residual[*v].abs() > limit).collect();
    q
}

fn gradient(s: &Surface, t: usize) -> Option<[f64; 2]> {
    let [a, b, c] = s.corners(t);
    let (ux, uy, uz) = (s.x[b] - s.x[a], s.y[b] - s.y[a], s.z[b] - s.z[a]);
    let (wx, wy, wz) = (s.x[c] - s.x[a], s.y[c] - s.y[a], s.z[c] - s.z[a]);
    let nz = ux * wy - uy * wx;
    (nz.abs() >= 1e-12).then_some([-(uy * wz - uz * wy) / nz, -(uz * wx - ux * wz) / nz])
}

/// Köşelerin komşuları. Sıra Java `HashSet` sırasıdır: komşu kotları o sırayla toplanır, son bit sıraya bağlıdır.
fn neighbors(s: &Surface) -> Vec<Vec<u32>> {
    let mut out: Vec<Vec<u32>> = vec![vec![]; s.x.len()];
    for t in &s.tri {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            for (p, q) in [(a, b), (b, a)] {
                out[p as usize].push(q);
            }
        }
    }
    let mut seen = HashSet::new();
    for v in &mut out {
        seen.clear();
        v.retain(|w| seen.insert(*w));
        java_order(v, 8);
    }
    out
}

/// Ekleme sırasındaki farklı anahtarları Java `HashMap<Integer, …>` gezinme sırasına dizer.
fn java_order(keys: &mut [u32], initial_capacity: usize) {
    let mut cap = initial_capacity;
    while keys.len() > cap * 3 / 4 {
        cap *= 2;
    }
    keys.sort_by_key(|k| (k ^ (k >> 16)) as usize & (cap - 1));
}

// --- düzeltme

/// Noktayı içeren üçgen (sınır dahil).
pub fn triangle_at(s: &Surface, x: f64, y: f64) -> Option<usize> {
    (0..s.tri.len()).find(|t| {
        let p = s.corners(*t).map(|v| s.xy(v));
        let d = [(0, 1), (1, 2), (2, 0)].map(|(i, j)| (p[j][0] - p[i][0]) * (y - p[i][1]) - (p[j][1] - p[i][1]) * (x - p[i][0]));
        d.iter().all(|d| *d >= 0.0) || d.iter().all(|d| *d <= 0.0)
    })
}

/// `max_dist` içindeki en yakın kenar (üçgen·3 + kenar sırası).
pub fn nearest_edge(s: &Surface, x: f64, y: f64, max_dist: f64) -> Option<usize> {
    nearest(3 * s.tri.len(), max_dist, |e| {
        let [a, b] = s.side(e).map(|v| s.xy(v as usize));
        segment_distance([x, y], a, b)
    })
}
pub fn nearest_vertex(s: &Surface, x: f64, y: f64, max_dist: f64) -> Option<usize> {
    nearest(s.x.len(), max_dist, |v| hypot(s.x[v] - x, s.y[v] - y))
}
fn nearest(n: usize, max: f64, f: impl Fn(usize) -> f64) -> Option<usize> {
    let mut best = (max, None);
    for i in 0..n {
        let d = f(i);
        if d < best.0 {
            best = (d, Some(i));
        }
    }
    best.1
}

/// İki üçgenin ortak kenarını öbür köşegene alır; dış kenarda ya da dörtgen dışbükey değilse `None`.
pub fn flip_edge(s: &Surface, e: usize) -> Option<Surface> {
    let (t, j) = (e / 3, e % 3);
    let [a, b, c] = [j, (j + 1) % 3, (j + 2) % 3].map(|k| s.tri[t][k]);
    let (t2, d) = (0..s.tri.len()).filter(|u| *u != t).find_map(|u| {
        let q = s.tri[u];
        let opposite = |p: u32, r: u32| (0..3).filter(|k| q[*k] == p && q[(k + 1) % 3] == r).map(|k| q[(k + 2) % 3]).next_back();
        opposite(b, a).or_else(|| opposite(a, b)).map(|d| (u, d))
    })?;
    let p = |v: u32| s.xy(v as usize);
    let side = |r: u32| (p(d)[0] - p(c)[0]) * (p(r)[1] - p(c)[1]) - (p(d)[1] - p(c)[1]) * (p(r)[0] - p(c)[0]);
    if side(a) * side(b) >= 0.0 {
        return None;
    }
    let mut out = s.clone();
    out.tri[t] = [c, a, d];
    out.tri[t2] = [d, b, c];
    Some(out)
}

/// Köşeyi çıkarır; oluşan boşluk (komşu halka) yeniden üçgenlenir. Sınırdaki köşede yalnız üçgenler silinir.
pub fn remove_vertex(s: &Surface, v: usize) -> Surface {
    let v = v as u32;
    let in_star = |t: usize| s.tri[t].contains(&v);
    // halka: her üçgenin v'nin karşısındaki kenarı (b→c)
    let mut next: HashMap<u32, (u32, u32)> = HashMap::new();
    let mut keys = vec![];
    for t in (0..s.tri.len()).filter(|t| in_star(*t)) {
        let k = s.tri[t].iter().position(|w| *w == v).unwrap_or(0);
        let (b, c) = (s.tri[t][(k + 1) % 3], s.tri[t][(k + 2) % 3]);
        if next.insert(b, (c, s.tri_layer[t])).is_none() {
            keys.push(b);
        }
    }
    java_order(&mut keys, 16); // halkanın başı ve eşitlikte katman bu sıraya bağlı
    let Some(&first) = keys.first() else { return s.clone() };
    let mut ring = vec![];
    let mut cur = Some(first);
    while let Some(c) = cur.filter(|_| ring.len() <= next.len()) {
        ring.push(c);
        cur = next.get(&c).map(|n| n.0);
        if cur == Some(first) {
            break;
        }
    }
    let rest = s.keep(|t| !in_star(t));
    if cur != Some(first) || ring.len() != next.len() || ring.len() < 3 {
        return rest;
    }
    let xy: Vec<f64> = ring.iter().flat_map(|v| s.xy(*v as usize)).collect();
    let layers: Vec<u32> = keys.iter().map(|k| next[k].1).collect();
    let count = |l: &u32| layers.iter().filter(|m| *m == l).count();
    let layer = layers.iter().rev().max_by_key(|l| count(l)).copied().unwrap_or(0);
    let mut out = s.clone();
    let mut kept = (0..s.tri.len()).map(|t| !in_star(t));
    out.tri.retain(|_| kept.next().unwrap_or(false));
    let mut kept = (0..s.tri.len()).map(|t| !in_star(t));
    out.tri_layer.retain(|_| kept.next().unwrap_or(false));
    for e in ear_clip(&xy).chunks_exact(3) {
        out.tri.push([0, 1, 2].map(|k| ring[e[k] as usize]));
        out.tri_layer.push(layer);
        let t = out.tri.len() - 1;
        if out.area2(t) < 0.0 {
            out.tri[t].swap(0, 1);
        }
    }
    out.keep(|_| true)
}

/// Yüzeyleri tek yüzeyde toplar; aynı adlı katmanlar birleşir.
pub fn merge(parts: &[Surface]) -> Surface {
    let mut s = Surface::default();
    for p in parts {
        let off = s.x.len() as u32;
        s.x.extend(&p.x);
        s.y.extend(&p.y);
        s.z.extend(&p.z);
        s.tri.extend(p.tri.iter().map(|t| t.map(|v| v + off)));
        let map: Vec<u32> = p
            .layers
            .iter()
            .map(|n| {
                let at = s.layers.iter().position(|l| l == n).unwrap_or_else(|| {
                    s.layers.push(n.clone());
                    s.layers.len() - 1
                });
                at as u32
            })
            .collect();
        s.tri_layer.extend(p.tri_layer.iter().map(|l| map[*l as usize]));
    }
    s
}

// --- düzlem geometrisi

pub fn in_polygon(p: &[[f64; 2]], x: f64, y: f64) -> bool {
    let mut inside = false;
    let Some(mut j) = p.last() else { return false };
    for i in p {
        if (i[1] > y) != (j[1] > y) && x < (j[0] - i[0]) * (y - i[1]) / (j[1] - i[1]) + i[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Noktanın doğru parçasına uzaklığı.
pub fn segment_distance(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    hypot(p[0] - a[0] - t * dx, p[1] - a[1] - t * dy)
}
