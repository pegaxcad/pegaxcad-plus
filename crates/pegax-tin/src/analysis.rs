//! Arazi hesapları: kesit, enkesit, hacim, eşyükselti, eğim sınıfları, su akışı, ölçü karşılaştırması, araziye oturtma.
//! Bütün koordinatlar dünya koordinatıdır.

use crate::{java_round, Builder, Tin, TinModel};
use pegax_geom::math::hypot;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// Yalnız seçilen katmanlardaki üçgenler (ör. "mevcut zemin", "proje"); boşsa `None`.
pub fn subset(t: &TinModel, keep: impl Fn(u32) -> bool) -> Option<TinModel> {
    let mut b = Builder::default();
    for k in (0..t.triangle_count()).filter(|k| keep(t.tri_layer[*k])) {
        b.add(t.corners(k).map(|v| t.world(v)), t.tri_layer[k]).ok()?;
    }
    b.build()
}

/// Hat boyunca örnekler. Hat: (x, y) noktaları.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    /// hattın başından yatay uzaklık (enkesitte eksenden; sol −, sağ +)
    pub d: Vec<f64>,
    pub xy: Vec<[f64; 2]>,
    /// model kotu; model dışında NaN
    pub z: Vec<f64>,
    /// hat köşelerinin uzaklıkları
    pub breaks: Vec<f64>,
}

impl Profile {
    /// Uzaklıktaki kot (doğrusal); dışında NaN.
    pub fn z_at(&self, s: f64) -> f64 {
        let d = &self.d;
        if d.is_empty() || !(s >= d[0] && s <= d[d.len() - 1]) {
            return f64::NAN;
        }
        let hi = d.partition_point(|v| *v <= s).clamp(1, (d.len() - 1).max(1)).min(d.len() - 1);
        let lo = hi.saturating_sub(1);
        let span = d[hi] - d[lo];
        if span <= 0.0 {
            self.z[lo]
        } else {
            self.z[lo] + (self.z[hi] - self.z[lo]) * (s - d[lo]) / span
        }
    }
}

pub fn path_length(path: &[[f64; 2]]) -> f64 {
    path.windows(2).fold(0.0, |s, w| s + hypot(w[1][0] - w[0][0], w[1][1] - w[0][1]))
}

/// Hat üzerinde `s` uzaklığındaki nokta ve doğrultu (birim vektör).
pub fn point_at(path: &[[f64; 2]], s: f64) -> ([f64; 2], [f64; 2]) {
    let mut acc = 0.0;
    for (i, w) in path.windows(2).enumerate() {
        let ([x, y], dx, dy) = (w[0], w[1][0] - w[0][0], w[1][1] - w[0][1]);
        let l = hypot(dx, dy);
        if l <= 0.0 {
            continue;
        }
        if acc + l >= s || i + 2 == path.len() {
            let f = ((s - acc) / l).clamp(0.0, 1.0);
            return ([x + dx * f, y + dy * f], [dx / l, dy / l]);
        }
        acc += l;
    }
    (path.first().copied().unwrap_or_default(), [1.0, 0.0])
}

/// `step` verilmezse (0) hat uzunluğuna göre: en çok ~4000 örnek, en az 2 cm aralık.
pub fn profile(t: &Tin, path: &[[f64; 2]], step: f64) -> Profile {
    let st = if step > 0.0 { step } else { (path_length(path) / 4000.0).clamp(0.02, 5.0) };
    let mut p = Profile { breaks: vec![0.0], ..Default::default() };
    let mut acc = 0.0;
    for (i, w) in path.windows(2).enumerate() {
        let ([x0, y0], [x1, y1]) = (w[0], w[1]);
        let l = hypot(x1 - x0, y1 - y0);
        let m = ((l / st).ceil() as i32).max(1);
        for k in (i > 0) as i32..=m {
            let f = k as f64 / m as f64;
            let (x, y) = (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
            p.d.push(acc + l * f);
            p.xy.push([x, y]);
            p.z.push(t.z_at(x, y));
        }
        acc += l;
        p.breaks.push(acc);
    }
    p
}

/// `a`–`b` doğru parçasının yüzeyle tam kesiti: (`a`'dan uzaklık, kot). Örnekleme yoktur, noktalar üçgen kenarlarındadır.
/// Yüzeyin dışında kalan aralık iki noktanın arasına konan NaN kotla ayrılır.
pub fn ground_line(t: &Tin, a: [f64; 2], b: [f64; 2]) -> Vec<[f64; 2]> {
    let (o, m) = (t.m.origin, &t.m);
    let (ax, ay, bx, by) = (a[0] - o[0], a[1] - o[1], b[0] - o[0], b[1] - o[1]);
    let (dx, dy) = (bx - ax, by - ay);
    let length = hypot(dx, dy);
    if length.is_nan() || length <= 0.0 {
        return vec![];
    }
    // parçanın geçtiği hücrelerdeki üçgenler; kenar yuvarlaması için birer hücre payı
    let mut tris = vec![];
    let row = |y: f64| (y - t.g0[1]) / t.cell;
    let rows = |v: f64| v.clamp(-1.0, t.gh as f64) as i32;
    for cy in rows(row(ay.min(by)).floor()).max(0)..=rows(row(ay.max(by)).floor()).min(t.gh - 1) {
        let (y0, y1) = (t.g0[1] + (cy as f64 - 0.01) * t.cell, t.g0[1] + (cy as f64 + 1.01) * t.cell);
        let (mut x0, mut x1) = (ax.min(bx), ax.max(bx));
        if dy.abs() > 1e-12 {
            let at = |y: f64| ax + dx * ((y - ay) / dy).clamp(0.0, 1.0);
            (x0, x1) = (at(y0).min(at(y1)), at(y0).max(at(y1)));
        }
        let col = |x: f64| ((x - t.g0[0]) / t.cell).floor().clamp(-1.0, t.gw as f64) as i32;
        for cx in (col(x0 - 0.01 * t.cell)).max(0)..=col(x1 + 0.01 * t.cell).min(t.gw - 1) {
            let c = (cy * t.gw + cx) as usize;
            tris.extend_from_slice(&t.cell_tris[t.cell_start[c] as usize..t.cell_start[c + 1] as usize]);
        }
    }
    tris.sort_unstable();
    tris.dedup();
    // her üçgende parçanın içeride kalan aralığı: [f0, f1], uçlardaki kotlar
    let mut spans: Vec<[f64; 4]> = tris
        .into_iter()
        .filter_map(|k| {
            let c = m.corners(k as usize);
            let g = m.gradient(k as usize)?;
            let (mut f0, mut f1) = (0.0f64, 1.0f64);
            let p = c.map(|v| [m.x[v], m.y[v]]);
            let turn = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
            for i in 0..3 {
                let (q, r) = (p[i], p[(i + 1) % 3]);
                let (ex, ey) = ((r[0] - q[0]) * turn.signum(), (r[1] - q[1]) * turn.signum());
                // kenarın iç yanına uzaklık, f'ye göre doğrusal
                let start = ex * (ay - q[1]) - ey * (ax - q[0]);
                let rate = ex * dy - ey * dx;
                if rate.abs() <= 1e-12 * hypot(ex, ey) * length {
                    if start < -1e-9 * hypot(ex, ey) {
                        return None;
                    }
                } else if rate > 0.0 {
                    f0 = f0.max(-start / rate);
                } else {
                    f1 = f1.min(-start / rate);
                }
            }
            let z = |f: f64| m.z[c[0]] + g[0] * (ax + dx * f - p[0][0]) + g[1] * (ay + dy * f - p[0][1]);
            ((f1 - f0) * length > 1e-9).then(|| [f0, f1, z(f0), z(f1)])
        })
        .collect();
    spans.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let eps = 1e-6 / length;
    let mut out: Vec<[f64; 2]> = vec![];
    let mut end = f64::NEG_INFINITY;
    for [mut f0, f1, mut z0, z1] in spans {
        if f1 <= end + eps {
            continue; // kenar üstünden giden parçada komşu üçgen ya da üst üste binen yüzey
        }
        if f0 < end {
            z0 += (z1 - z0) * (end - f0) / (f1 - f0);
            f0 = end;
        }
        match out.last() {
            None => out.push([f0 * length, z0]),
            Some(_) if f0 > end + eps => out.extend([[(end + f0) / 2.0 * length, f64::NAN], [f0 * length, z0]]),
            Some(l) if (l[1] - z0).abs() > 1e-6 => out.push([f0 * length, z0]),
            _ => {}
        }
        out.push([f1 * length, z1]);
        end = f1;
    }
    out
}

/// Enkesit: hat üzerinde `s` noktasında hatta dik, sola ve sağa `half` metre.
pub fn cross_section(t: &Tin, path: &[[f64; 2]], s: f64, half: f64) -> Profile {
    let ([x, y], [ux, uy]) = point_at(path, s);
    let (nx, ny) = (uy, -ux);
    let line = [[x - nx * half, y - ny * half], [x + nx * half, y + ny * half]];
    let mut p = profile(t, &line, (half / 400.0).clamp(0.01, 1.0));
    p.d.iter_mut().for_each(|d| *d -= half);
    p.breaks = vec![-half, 0.0, half];
    p
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Volume {
    /// m³
    pub cut: f64,
    pub fill: f64,
    /// m²
    pub cut_area: f64,
    pub fill_area: f64,
    pub area: f64,
    /// hesap hücresinin boyu, m
    pub cell: f64,
}

/// Hücre sayısı sınırı.
pub const MAX_CELLS: usize = 800_000;

/// Hacim ızgarası: alanı tam bölen hücreler (kenarda model dışına taşan şerit kalmaz).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Cells {
    from: [f64; 2],
    size: [f64; 2],
    n: [i32; 2],
}
impl Cells {
    fn new(ground: &Tin, polygon: Option<&[[f64; 2]]>, max_cells: usize) -> Option<Cells> {
        let (mut b0, mut b1) = ([ground.min[0], ground.min[1]], [ground.max[0], ground.max[1]]);
        if let Some(p) = polygon.filter(|p| p.len() >= 3) {
            for k in 0..2 {
                b0[k] = p.iter().fold(f64::MAX, |a, q| a.min(q[k])).max(b0[k]);
                b1[k] = p.iter().fold(-f64::MAX, |a, q| a.max(q[k])).min(b1[k]);
            }
        }
        if b1[0] <= b0[0] || b1[1] <= b0[1] {
            return None;
        }
        let c0 = ((b1[0] - b0[0]) * (b1[1] - b0[1]) / max_cells as f64).sqrt().max(0.02);
        let n = [0, 1].map(|k| (((b1[k] - b0[k]) / c0).ceil() as i32).max(1));
        Some(Cells { from: b0, size: [0, 1].map(|k| (b1[k] - b0[k]) / n[k] as f64), n })
    }
    fn at(&self, k: usize, i: i32) -> f64 {
        self.from[k] + (i as f64 + 0.5) * self.size[k]
    }
    /// Hücre merkezleri satır satır; çokgen verilirse yalnız içindekiler.
    fn each(&self, polygon: Option<&[[f64; 2]]>, mut f: impl FnMut(usize, f64, f64)) {
        let mut xs: Vec<f64> = vec![];
        for j in 0..self.n[1] {
            let y = self.at(1, j);
            // bu satırın çokgenle kesişimleri (çift-tek kuralı; hakemdeki gibi en çok 64)
            xs.clear();
            if let Some(p) = polygon {
                for (i, a) in p.iter().enumerate() {
                    let b = p[(i + 1) % p.len()];
                    if (a[1] > y) != (b[1] > y) && xs.len() < 64 {
                        xs.push(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
                    }
                }
                xs.sort_unstable_by(f64::total_cmp);
            }
            for i in 0..self.n[0] {
                let x = self.at(0, i);
                if polygon.is_none() || xs.iter().take_while(|v| **v < x).count() % 2 == 1 {
                    f(j as usize * self.n[0] as usize + i as usize, x, y);
                }
            }
        }
    }
}

impl Volume {
    fn empty(c: &Cells) -> Volume {
        Volume { cell: (c.size[0] * c.size[1]).sqrt(), ..Default::default() }
    }
    /// Kot farkı `dz` olan hücre; NaN sayılmaz.
    fn add(&mut self, dz: f64, ca: f64) {
        if dz.is_nan() {
            return;
        }
        self.area += ca;
        if dz > 0.0 {
            self.cut += dz * ca;
            self.cut_area += ca;
        } else if dz < 0.0 {
            self.fill += -dz * ca;
            self.fill_area += ca;
        }
    }
}

/// Zemin ile proje kotu (`design`; NaN olan hücre sayılmaz) arasında kazı (zemin üstte) ve dolgu. Çokgen verilirse yalnız
/// içi. Düzenli ızgarayla, hücre merkezinden; hücre boyu alana göre.
pub fn volume(ground: &Tin, design: impl Fn(f64, f64) -> f64, polygon: Option<&[[f64; 2]]>, max_cells: usize) -> Volume {
    let Some(c) = Cells::new(ground, polygon, max_cells) else { return Volume::default() };
    let mut v = Volume::empty(&c);
    c.each(polygon, |_, x, y| v.add(ground.z_at(x, y) - design(x, y), c.size[0] * c.size[1]));
    v
}

/// Karşılaştırılan yüzey ya da kot.
#[derive(Clone, Debug)]
pub enum Against {
    Surface(Arc<Tin>),
    Level(f64),
}

/// [`volume`]'un hücreleri: yüzeyin bir yeri değişince yalnız oradaki hücreler yeniden hesaplanır. Toplam her zaman bütün hücrelerden
/// ve aynı sırayla alınır; sonuç baştan hesaplananla bit bit aynıdır.
#[derive(Debug)]
pub struct VolumeCells {
    ground: Arc<Tin>,
    against: Against,
    polygon: Option<Vec<[f64; 2]>>,
    cells: Cells,
    /// zemin − proje; hesaba girmeyen hücrede NaN
    dz: Vec<f64>,
    /// son hesapta kotu yeniden bulunan hücre sayısı
    pub counted: usize,
    pub volume: Volume,
}
impl VolumeCells {
    pub fn new(
        old: Option<VolumeCells>,
        ground: &Arc<Tin>,
        against: Against,
        polygon: Option<&[[f64; 2]]>,
        max_cells: usize,
    ) -> Option<VolumeCells> {
        let cells = Cells::new(ground, polygon, max_cells)?;
        // hücrelerin yeri aynıysa hangi arama hücrelerinde kot aynı kaldı; `None`: hepsinde
        let kept = |new: &Arc<Tin>, old: &Arc<Tin>| if Arc::ptr_eq(new, old) { Some(None) } else { new.same_cells(old).map(Some) };
        // üçgeni ızgarasından çok yüzeyde eskisiyle karşılaştırmak, hacmi baştan bulmaktan uzun sürer
        let small = ground.m.triangle_count() < cells.n[0] as usize * cells.n[1] as usize;
        let known = old.filter(|o| small && o.cells == cells && o.polygon.as_deref() == polygon).and_then(|o| {
            let g = kept(ground, &o.ground)?;
            let d = match (&against, &o.against) {
                (Against::Surface(a), Against::Surface(b)) => kept(a, b)?,
                (Against::Level(a), Against::Level(b)) if a.to_bits() == b.to_bits() => None,
                _ => return None,
            };
            Some((g, d, o.dz))
        });
        let level = |x: f64, y: f64| match &against {
            Against::Surface(t) => t.z_at(x, y),
            Against::Level(z) => *z,
        };
        let (same, mut dz) = match known {
            Some((g, d, dz)) => (Some((g, d)), dz),
            None => (None, vec![f64::NAN; cells.n[0] as usize * cells.n[1] as usize]),
        };
        let stays = |t: &Tin, same: &Option<Vec<bool>>, x: f64, y: f64| same.as_ref().is_none_or(|s| t.cell_of(x, y).is_none_or(|c| s[c]));
        let holds = |x: f64, y: f64| {
            same.as_ref()
                .is_some_and(|(g, d)| stays(ground, g, x, y) && if let Against::Surface(t) = &against { stays(t, d, x, y) } else { true })
        };
        let (mut volume, mut counted, area) = (Volume::empty(&cells), 0, cells.size[0] * cells.size[1]);
        cells.each(polygon, |k, x, y| {
            if !holds(x, y) {
                dz[k] = ground.z_at(x, y) - level(x, y);
                counted += 1;
            }
            volume.add(dz[k], area);
        });
        Some(VolumeCells { ground: ground.clone(), against, polygon: polygon.map(<[_]>::to_vec), cells, dz, counted, volume })
    }
    /// Izgaranın hücre sayısı.
    pub fn total(&self) -> usize {
        self.dz.len()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Contour {
    pub level: f64,
    /// ana eğri: her 5'inci
    pub major: bool,
    pub points: Vec<[f64; 2]>,
}

/// Önerilen aralık: en çok ~25 eğri.
pub fn suggest_interval(range: f64) -> f64 {
    let steps = [0.1, 0.25, 0.5, 1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0];
    steps.into_iter().find(|s| range / s <= 25.0).unwrap_or(100.0)
}

/// Eşyükselti seviyesi sınırı.
pub const MAX_LEVELS: f64 = 100_000.0;
/// Eşyükselti parçası sınırı.
pub const MAX_SEGMENTS: usize = 600_000;

/// Eşyükseltiler, alçaktan yükseğe. Her üçgen düzlemle kesişir, parçalar uçlarından (mm) zincirlenir.
pub fn contours(t: &Tin, interval: f64, max_segments: usize) -> Vec<Contour> {
    let mut by_level: BTreeMap<i32, Vec<[f64; 4]>> = BTreeMap::new();
    // sayılamayacak kadar çok seviye (bozuk kot ya da aralık): hakemin döngüsü burada bitmez
    let levels = (t.max[2] - t.min[2]) / interval;
    let index = t.max[2].abs().max(t.min[2].abs()) / interval;
    if !(interval > 0.0 && levels <= MAX_LEVELS && index < i32::MAX as f64) {
        return vec![];
    }
    let m = &t.m;
    let mut total = 0;
    'all: for k in 0..m.triangle_count() {
        let c = m.corners(k);
        let z = c.map(|v| m.z[v]);
        let (lo, hi) = (z[0].min(z[1].min(z[2])), z[0].max(z[1].max(z[2])));
        let mut lv = (lo / interval).ceil() as i64;
        while lv as f64 * interval <= hi {
            // köşe "seviyede ya da üstünde" sayılır; seviyedeki köşeden geçen eğri tek parça olarak sürer
            let level = lv as f64 * interval;
            let (mut p, mut n) = ([0.0; 4], 0);
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                if (z[i] >= level) != (z[j] >= level) && n < 4 {
                    let f = (level - z[i]) / (z[j] - z[i]);
                    p[n] = m.x[c[i]] + (m.x[c[j]] - m.x[c[i]]) * f;
                    p[n + 1] = m.y[c[i]] + (m.y[c[j]] - m.y[c[i]]) * f;
                    n += 2;
                }
            }
            if n == 4 && ((p[0] - p[2]).abs() > 1e-9 || (p[1] - p[3]).abs() > 1e-9) {
                by_level.entry(lv as i32).or_default().push(p);
                total += 1;
            }
            if total > max_segments {
                break 'all;
            }
            lv += 1;
        }
    }
    by_level.into_iter().flat_map(|(lv, segs)| chain(lv as f64 * interval, lv % 5 == 0, &segs, m.origin)).collect()
}

/// Uçları birleştiren anahtar: mm'ye yuvarlanmış yer.
fn key(p: [f64; 2]) -> i64 {
    (java_round(p[0] * 1000.0) << 32) ^ (java_round(p[1] * 1000.0) & 0xffff_ffff)
}
/// [`chain`]'in atlayıp ayrı çizgi yapacağı, iki ucu aynı milimetreye düşen parça mı.
pub fn is_speck(s: &[f64; 4]) -> bool {
    key([s[0], s[1]]) == key([s[2], s[3]])
}

/// Bir seviyenin parçalarını uç uca (mm) bağlar; parçalar `origin`'e göredir.
pub fn chain(level: f64, major: bool, segs: &[[f64; 4]], origin: [f64; 2]) -> Vec<Contour> {
    let end = |e: usize| [segs[e / 2][2 * (e % 2)], segs[e / 2][2 * (e % 2) + 1]];
    // uç noktası → oraya düşen parça uçları (2·parça + uç)
    let mut ends: Vec<(i64, usize)> = (0..2 * segs.len()).map(|e| (key(end(e)), e)).collect();
    ends.sort_unstable();
    let mut index = HashMap::with_capacity(segs.len());
    for (i, e) in ends.iter().enumerate() {
        index.entry(e.0).or_insert(i);
    }
    let mut used = vec![false; segs.len()];
    let mut out = vec![];
    for s0 in 0..segs.len() {
        if std::mem::replace(&mut used[s0], true) {
            continue;
        }
        let mut walk = |from: usize, points: &mut Vec<[f64; 2]>| {
            let mut p = end(from);
            loop {
                let k = key(p);
                let next = ends[index[&k]..].iter().take_while(|e| e.0 == k).find(|e| !used[e.1 / 2]);
                let Some(&(_, e)) = next else { return };
                used[e / 2] = true;
                p = end(e ^ 1);
                points.push(p);
            }
        };
        let (mut forward, mut back) = (vec![], vec![]);
        walk(2 * s0 + 1, &mut forward);
        walk(2 * s0, &mut back);
        let local = back.into_iter().rev().chain([end(2 * s0), end(2 * s0 + 1)]).chain(forward);
        out.push(Contour { level, major, points: local.map(|p| [p[0] + origin[0], p[1] + origin[1]]).collect() });
    }
    out
}

/// Eğim sınıfı sınırları (%): düz, hafif, dik, çok dik.
pub const SLOPE_CLASSES: [f64; 3] = [5.0, 15.0, 30.0];

pub fn slope_class(percent: f64) -> usize {
    SLOPE_CLASSES.iter().filter(|c| percent >= **c).count()
}

/// Bu eğimin (%) altı düz sayılır: yönü yoktur.
pub const FLAT: f64 = 0.3;

/// Üçgenin baktığı yön (suyun aktığı): 0 düz, 1–8 kuzeyden saat yönünde kuzey, kuzeydoğu, doğu …
pub fn aspect_class([percent, azimuth]: [f64; 2]) -> usize {
    if percent >= FLAT {
        1 + ((azimuth + 25.0) / 50.0).floor() as usize % 8
    } else {
        0
    }
}

/// Eğim sınıflarının plan alanları, m².
pub fn slope_areas(m: &TinModel) -> [f64; 4] {
    let mut out = [0.0; 4];
    for k in 0..m.triangle_count() {
        out[slope_class(m.slope_at(k)[0])] += m.plan_area_of(k);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    pub at: [f64; 3],
    /// akış yönü (plan, birim)
    pub dir: [f64; 2],
    /// %
    pub slope: f64,
}

/// Su akışı: üçgenlerin en dik iniş yönü (ızgarayla ~`max_arrows`'a seyreltilir) ve çukurlar (bütün komşularından alçak,
/// sınırda olmayan köşeler; köşe sırasıyla).
pub fn flow(t: &Tin, max_arrows: usize) -> (Vec<Arrow>, Vec<[f64; 3]>) {
    let m = &t.m;
    let ext = (t.max[0] - t.min[0]).max(t.max[1] - t.min[1]);
    let cell = (ext / (max_arrows as f64).sqrt()).max(0.5);
    let mut taken = HashSet::new();
    let mut arrows = vec![];
    for k in 0..m.triangle_count() {
        let [a, b, c] = m.corners(k);
        let mean = |v: &[f64]| (v[a] + v[b] + v[c]) / 3.0;
        let (cx, cy) = (mean(&m.x), mean(&m.y));
        let Some([gx, gy]) = m.gradient(k) else { continue };
        let l = hypot(gx, gy);
        let slope = l * 100.0;
        if slope < FLAT || !taken.insert(((cx / cell).floor() as i64, (cy / cell).floor() as i64)) {
            continue;
        }
        arrows.push(Arrow { at: [cx + m.origin[0], cy + m.origin[1], mean(&m.z)], dir: [-gx / l, -gy / l], slope });
    }
    // çukur: kenarı iki üçgende de bulunan (iç) köşe, en az 3 komşu, hepsi yüksek
    let mut uses: HashMap<(u32, u32), u32> = HashMap::with_capacity(m.tri.len() / 2);
    for t in m.tri.chunks_exact(3) {
        for (p, q) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *uses.entry((p.min(q), p.max(q))).or_default() += 1;
        }
    }
    let mut degree = vec![0u32; m.x.len()];
    let mut pit = vec![true; m.x.len()];
    for (&(p, q), &n) in &uses {
        for (v, w) in [(p as usize, q as usize), (q as usize, p as usize)] {
            degree[v] += 1;
            pit[v] &= n != 1 && m.z[w] > m.z[v] + 1e-6;
        }
    }
    let sinks = (0..m.x.len()).filter(|v| pit[*v] && degree[*v] >= 3).map(|v| m.world(v)).collect();
    (arrows, sinks)
}

/// Ölçülen kot − model kotu (+: nokta modelin üstünde); model dışında ya da kotsuzda `None`.
pub fn compare(t: &Tin, x: f64, y: f64, h: f64) -> Option<f64> {
    Some(h - t.z_at(x, y)).filter(|d| !d.is_nan())
}

/// Çizgi parçalarını yüzeye oturtur: `step` aralıkla örneklenir, model dışı kısımlar atlanır.
pub fn drape(t: &Tin, segs: &[[f64; 4]], step: f64, max_verts: usize) -> Vec<Vec<[f64; 3]>> {
    let mut out: Vec<Vec<[f64; 3]>> = vec![];
    let mut total = 0;
    for &[x0, y0, x1, y1] in segs {
        if total >= max_verts {
            break;
        }
        if x0.max(x1) < t.min[0] || x0.min(x1) > t.max[0] || y0.max(y1) < t.min[1] || y0.min(y1) > t.max[1] {
            continue;
        }
        let m = ((hypot(x1 - x0, y1 - y0) / step).ceil() as i32).clamp(1, 2000);
        let samples: Vec<[f64; 3]> = (0..=m)
            .map(|k| {
                let f = k as f64 / m as f64;
                let (x, y) = (x0 + (x1 - x0) * f, y0 + (y1 - y0) * f);
                [x, y, t.z_at(x, y)]
            })
            .collect();
        for run in samples.split(|p| p[2].is_nan()).filter(|r| r.len() >= 2) {
            total += run.len();
            out.push(run.to_vec());
        }
    }
    out
}
