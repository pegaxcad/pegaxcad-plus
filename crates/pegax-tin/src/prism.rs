//! Kesin prizma yöntemiyle hacim: her zemin üçgeni sınırın ve proje yüzeyinin üçgenleriyle kesilir, kalan dışbükey parçada kot
//! farkı doğrusal olduğundan kazı ve dolgu sıfır çizgisinden kapalı formülle ayrılır; ızgara hatası yoktur.
//! Denetim yöntemi: eşit aralıklı kesitlerde ortalama alan ([`by_sections`]).

use crate::analysis::{chain, ground_line, is_speck, Contour};
use crate::Tin;
use pegax_geom::math::{cos, hypot, sin};
use pegax_geom::triangulate::ear_clip;

type P2 = [f64; 2];

#[derive(Clone, Copy)]
pub enum Design<'a> {
    Level(f64),
    Surface(&'a Tin),
}
impl Design<'_> {
    pub fn z_at(&self, x: f64, y: f64) -> f64 {
        match self {
            Design::Level(z) => *z,
            Design::Surface(t) => t.z_at(x, y),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prism {
    /// m³
    pub cut: f64,
    pub fill: f64,
    /// m²; iki yüzeyin ve sınırın ortak alanında
    pub cut_area: f64,
    pub fill_area: f64,
    pub area: f64,
    /// kazı ile dolgunun ayrıldığı çizgiler
    pub zero: Vec<Vec<P2>>,
}

/// Köşe: x, y (yerel) ve o yerdeki değer.
type V = [f64; 3];

fn mix(a: V, b: V, t: f64) -> V {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// Dışbükey çokgenin `a → b` doğrusunun solunda kalanı.
fn half_plane(p: &[V], a: P2, b: P2, out: &mut Vec<V>) {
    out.clear();
    let side = |v: &V| (b[0] - a[0]) * (v[1] - a[1]) - (b[1] - a[1]) * (v[0] - a[0]);
    for i in 0..p.len() {
        let (u, v) = (p[i], p[(i + 1) % p.len()]);
        let (s, t) = (side(&u), side(&v));
        if s >= 0.0 {
            out.push(u);
        }
        if (s > 0.0 && t < 0.0) || (s < 0.0 && t > 0.0) {
            out.push(mix(u, v, s / (s - t)));
        }
    }
}

/// Dışbükey çokgenin üçgenle ortak parçası.
fn common(mut p: Vec<V>, mut t: [P2; 3]) -> Vec<V> {
    let turn = (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[2][0] - t[0][0]) * (t[1][1] - t[0][1]);
    if turn < 0.0 {
        t.swap(1, 2);
    }
    let mut next = Vec::with_capacity(p.len() + 3);
    for i in 0..3 {
        half_plane(&p, t[i], t[(i + 1) % 3], &mut next);
        std::mem::swap(&mut p, &mut next);
        if p.len() < 3 {
            return vec![];
        }
    }
    p
}

fn box_of(p: impl Iterator<Item = P2>) -> [f64; 4] {
    p.fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| {
        [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]
    })
}
fn apart(a: &[f64; 4], b: &[f64; 4]) -> bool {
    a[0] > b[2] || b[0] > a[2] || a[1] > b[3] || b[1] > a[3]
}

struct Sum {
    p: Prism,
    zero: Vec<[f64; 4]>,
}
impl Sum {
    /// Kot farkı (zemin − proje) köşelerinde verilen dışbükey parça.
    fn add(&mut self, piece: &[V]) {
        for i in 1..piece.len().saturating_sub(1) {
            let v = [piece[0], piece[i], piece[i + 1]];
            let a = ((v[1][0] - v[0][0]) * (v[2][1] - v[0][1]) - (v[2][0] - v[0][0]) * (v[1][1] - v[0][1])).abs() / 2.0;
            let total = a * (v[0][2] + v[1][2] + v[2][2]) / 3.0;
            self.p.area += a;
            let above = v.iter().filter(|q| q[2] > 0.0).count();
            let below = v.iter().filter(|q| q[2] < 0.0).count();
            if above == 0 || below == 0 {
                if above > 0 {
                    self.p.cut += total;
                    self.p.cut_area += a;
                    // sıfır çizgisi üçgenlerin kenarından geçiyorsa (kotu proje kotu olan eşyükselti) yalnız kazı yanından alınır
                    if let [m, n] = v.iter().filter(|q| q[2] == 0.0).collect::<Vec<_>>()[..] {
                        self.zero.extend(Some([m[0], m[1], n[0], n[1]]).filter(|s| !is_speck(s)));
                    }
                } else if below > 0 {
                    self.p.fill -= total;
                    self.p.fill_area += a;
                }
                continue;
            }
            // tek başına kalan köşe: öteki ikisi onun tersi yönünde ya da sıfırda
            let sign = if above == 1 { 1.0 } else { -1.0 };
            let k = v.iter().position(|q| q[2] * sign > 0.0).expect("ayrı köşe");
            let (o, q, r) = (v[k], v[(k + 1) % 3], v[(k + 2) % 3]);
            let (s, t) = (o[2] / (o[2] - q[2]), o[2] / (o[2] - r[2]));
            let (tip, volume) = (a * s * t, a * s * t * o[2].abs() / 3.0);
            let rest = volume - sign * total;
            let (one, two) = ((volume, tip), (rest, a - tip));
            let (cut, fill) = if sign > 0.0 { (one, two) } else { (two, one) };
            self.p.cut += cut.0;
            self.p.cut_area += cut.1;
            self.p.fill += fill.0;
            self.p.fill_area += fill.1;
            let (m, n) = (mix(o, q, s), mix(o, r, t));
            self.zero.extend(Some([m[0], m[1], n[0], n[1]]).filter(|s| !is_speck(s)));
        }
    }
}

/// `ring` verilmezse iki yüzeyin ortak alanının bütünü. Kendi üstüne binen (bozuk) zeminde alan iki kez sayılır.
pub fn volume(ground: &Tin, design: Design, ring: Option<&[P2]>) -> Prism {
    let mut sum = Sum { p: Prism::default(), zero: vec![] };
    pieces(ground, design, ring, |_, p| sum.add(p));
    let lines: Vec<Contour> = chain(0.0, false, &sum.zero, ground.m.origin);
    sum.p.zero = lines.into_iter().map(|c| c.points).collect();
    sum.p
}

/// Kot farkının (zemin − proje) doğrusal olduğu dışbükey parçalar: `f`, zemin üçgeninin sırasını ve parçanın köşelerini (yerel x, y
/// ve fark) alır.
pub fn pieces(ground: &Tin, design: Design, ring: Option<&[P2]>, mut f: impl FnMut(usize, &[[f64; 3]])) {
    let o = ground.m.origin;
    let local = |p: &P2| [p[0] - o[0], p[1] - o[1]];
    let bounds = ring.map(|r| {
        let xy: Vec<f64> = r.iter().flat_map(local).collect();
        ear_clip(&xy).chunks_exact(3).map(|t| [0, 1, 2].map(|k| [xy[2 * t[k] as usize], xy[2 * t[k] as usize + 1]])).collect::<Vec<_>>()
    });
    let boxes: Vec<[f64; 4]> = bounds.iter().flatten().map(|t| box_of(t.iter().copied())).collect();
    let all = box_of(boxes.iter().flat_map(|b| [[b[0], b[1]], [b[2], b[3]]]));
    let m = &ground.m;
    let mut near = vec![];
    for k in 0..m.triangle_count() {
        let t = m.corners(k).map(|v| [m.x[v], m.y[v], m.z[v]]);
        let b = box_of(t.iter().map(|v| [v[0], v[1]]));
        let mut one = |piece: Vec<V>| match design {
            Design::Level(z) => f(k, &piece.iter().map(|v| [v[0], v[1], v[2] - z]).collect::<Vec<_>>()),
            Design::Surface(r) => {
                let shift = [o[0] - r.m.origin[0], o[1] - r.m.origin[1]];
                let b = box_of(piece.iter().map(|v| [v[0], v[1]]));
                r.within([b[0] + shift[0], b[1] + shift[1], b[2] + shift[0], b[3] + shift[1]], &mut near);
                for j in &near {
                    let c = r.m.corners(*j as usize);
                    let Some(g) = r.m.gradient(*j as usize) else { continue };
                    let q = c.map(|v| [r.m.x[v] - shift[0], r.m.y[v] - shift[1]]);
                    let mut p = common(piece.clone(), q);
                    p.iter_mut().for_each(|v| v[2] -= r.m.z[c[0]] + g[0] * (v[0] - q[0][0]) + g[1] * (v[1] - q[0][1]));
                    f(k, &p);
                }
            }
        };
        match &bounds {
            None => one(t.to_vec()),
            Some(_) if apart(&b, &all) => {}
            Some(list) => {
                for (r, _) in list.iter().zip(&boxes).filter(|(_, rb)| !apart(&b, rb)) {
                    let p = common(t.to_vec(), *r);
                    if p.len() > 2 {
                        one(p);
                    }
                }
            }
        }
    }
}

/// İki kırık çizginin (uzaklık, kot) arasında kazı (birinci üstte) ve dolgu alanı; ikisinin de bulunduğu yerde.
pub fn between(ground: &[P2], design: &[P2]) -> [f64; 2] {
    let at = |l: &[P2], x: f64, after: bool| {
        // düşey adımda aralığın kendi yanındaki kot alınır
        let i = if after { l.partition_point(|p| p[0] <= x) } else { l.partition_point(|p| p[0] < x) };
        let (a, b) = (l.get(i.checked_sub(1)?)?, l.get(i)?);
        Some(a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])).filter(|v| !v.is_nan())
    };
    let mut xs: Vec<f64> = ground.iter().chain(design).map(|p| p[0]).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    let mut out = [0.0; 2];
    for w in xs.windows(2) {
        let d = |x: f64, after: bool| Some(at(ground, x, after)? - at(design, x, after)?);
        let (Some(a), Some(b)) = (d(w[0], true), d(w[1], false)) else { continue };
        let l = w[1] - w[0];
        if a * b < 0.0 {
            let t = a / (a - b);
            let (p, q) = (a * t * l / 2.0, b * (1.0 - t) * l / 2.0);
            [p, q].into_iter().for_each(|v| if v > 0.0 { out[0] += v } else { out[1] -= v });
        } else if a + b > 0.0 {
            out[0] += (a + b) / 2.0 * l;
        } else {
            out[1] -= (a + b) / 2.0 * l;
        }
    }
    out
}

/// Doğrunun sınırın içinde kalan parçaları, başından uzaklık olarak.
pub fn inside(ring: &[P2], a: P2, b: P2) -> Vec<P2> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = hypot(dx, dy);
    let side = |p: P2| ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx) / l;
    let mut hits = vec![];
    for i in 0..ring.len() {
        let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
        let (s, t) = (side(p), side(q));
        // köşe tek kez sayılsın
        if (s > 0.0) != (t > 0.0) {
            let f = s / (s - t);
            let c = [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f];
            hits.push(((c[0] - a[0]) * dx + (c[1] - a[1]) * dy) / l);
        }
    }
    hits.sort_by(f64::total_cmp);
    hits.chunks_exact(2).map(|h| [h[0].max(0.0), h[1].min(l)]).filter(|h| h[1] > h[0]).collect()
}

/// Bir kesit: başından uzaklığa göre zemin ve proje kotu, sınırın içindeki alanlar.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cut {
    pub ends: [P2; 2],
    pub ground: Vec<P2>,
    pub design: Vec<P2>,
    /// kazı, dolgu, m²
    pub area: [f64; 2],
}
pub fn section(ground: &Tin, design: Design, ring: Option<&[P2]>, a: P2, b: P2) -> Cut {
    let l = hypot(b[0] - a[0], b[1] - a[1]);
    let line = |r: P2| {
        let at = |d: f64| [a[0] + (b[0] - a[0]) * d / l, a[1] + (b[1] - a[1]) * d / l];
        let from = |t: &Tin| ground_line(t, at(r[0]), at(r[1])).into_iter().map(|p| [p[0] + r[0], p[1]]).collect::<Vec<_>>();
        let g = from(ground);
        let d = match design {
            Design::Level(z) => vec![[r[0], z], [r[1], z]],
            Design::Surface(t) => from(t),
        };
        (g, d)
    };
    let mut out = Cut { ends: [a, b], ..Default::default() };
    for r in ring.map_or(vec![[0.0, l]], |r| inside(r, a, b)) {
        let (g, d) = line(r);
        let s = between(&g, &d);
        out.area = [out.area[0] + s[0], out.area[1] + s[1]];
        // ayrı parçalar arasında kopukluk
        for (to, from) in [(&mut out.ground, g), (&mut out.design, d)] {
            if let (Some(p), Some(q)) = (to.last().copied(), from.first()) {
                to.push([(p[0] + q[0]) / 2.0, f64::NAN]);
            }
            to.extend(from);
        }
    }
    out
}

/// En kesit yöntemi: `angle` (radyan) doğrultusundaki `step` aralıklı kesitlerin alanları, uçlarda sıfır alanla ortalanır.
/// Kazı, dolgu (m³) ve kesit sayısı.
pub fn by_sections(ground: &Tin, design: Design, ring: Option<&[P2]>, angle: f64, step: f64) -> ([f64; 2], usize) {
    let corners =
        [[ground.min[0], ground.min[1]], [ground.max[0], ground.min[1]], [ground.max[0], ground.max[1]], [ground.min[0], ground.max[1]]];
    let (s, c) = (sin(angle), cos(angle));
    let area = ring.unwrap_or(&corners);
    let o = area[0];
    // u: kesit boyunca, v: kesitlere dik
    let turned = area.iter().map(|p| [(p[0] - o[0]) * c + (p[1] - o[1]) * s, (p[1] - o[1]) * c - (p[0] - o[0]) * s]);
    let b = box_of(turned);
    let mut total = [0.0; 2];
    let mut last = [0.0; 2];
    let (mut at, mut prev) = (b[1], b[1]);
    let mut n = 0;
    // ilk ve son kesit sınırın ucundadır: alanı uca gelen kenar varsa sıfır değildir
    loop {
        let v = at.clamp(b[1] + 1e-6, b[3] - 1e-6);
        let p = |u: f64| [o[0] + u * c - v * s, o[1] + u * s + v * c];
        let now = section(ground, design, ring, p(b[0] - 1.0), p(b[2] + 1.0)).area;
        if n > 0 {
            (0..2).for_each(|k| total[k] += (last[k] + now[k]) / 2.0 * (at - prev));
        }
        (last, prev, n) = (now, at, n + 1);
        if at >= b[3] || n > 100_000 {
            return (total, n);
        }
        at = (b[1] + step * n as f64).min(b[3]);
    }
}
