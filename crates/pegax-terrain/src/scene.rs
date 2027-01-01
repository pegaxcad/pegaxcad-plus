//! Üç boyutlu görünümün verisi: zemin, tasarlanan yol, karşılaştırma yüzeyi, araziye serilmiş çizim. Yolun altındaki zemin, yolun
//! ayak izi (şev uçları arası) üçgenlerden tam kesilerek çıkarılır; araya konan düşey yüzler zeminle şevin arasını kapatır.

use pegax_calc::earthwork::{cross_section, CrossSection, End};
use pegax_calc::road::Design;
use pegax_geom::math::{cos, hypot, sin};
use pegax_geom::triangulate::ear_clip;
use pegax_model::Drawing;
use pegax_tin::{analysis, prism, Tin};
use std::collections::{HashMap, HashSet};

/// Kesitlerin aralığı, m; uzun yolda en çok [`SLICES`] kesit.
const SLICE: f64 = 5.0;
const SLICES: f64 = 10_000.0;
/// Sürüş yolunun nokta aralığı ve en çok noktası.
const DRIVE: f64 = 1.0;
const DRIVES: f64 = 100_000.0;
/// Araziye serilen çizgi parçası, en çok.
const DRAPED: usize = 1_000_000;

/// Parçanın ne olduğu; arayüzdeki karşılığı `drawing/scene.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Part {
    Ground = 0,
    /// karşılaştırılan yüzey ya da kot
    Reference = 1,
    /// kaplama üstü
    Platform = 2,
    Cut = 3,
    Fill = 4,
    /// sağ şeridin ortası, eşit aralıklı noktalar (üçgeni yok)
    Drive = 5,
    Sewer = 6,
    Storm = 7,
    Water = 8,
    Manhole = 9,
    /// araziye serilmiş çizim; `color` katmanınki, `index` çizgi uçları
    Lines = 10,
    /// yol çizgileri: şerit kenarları ve ortası
    Marks = 11,
    /// zeminin karşılaştırmayla kesilmiş parçaları; `values`: zemin − karşılaştırma
    Difference = 12,
    /// çizimdeki 3B yüzler; `color` kendilerinindir
    Faces = 13,
    /// kotu olan çizgiler, kendi kotunda; `index` çizgi uçları
    Edges = 14,
    /// yükseltilmiş yapılar
    Building = 15,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub part: Part,
    /// 0xAARRGGBB; yalnız çizgilerde ve çizimdeki yüzlerde
    pub color: i32,
    /// dünya koordinatı
    pub points: Vec<[f64; 3]>,
    pub index: Vec<u32>,
    /// noktaların değerleri; yalnız [`Part::Difference`]'ta
    pub values: Vec<f32>,
}
impl Mesh {
    pub fn new(part: Part) -> Mesh {
        Mesh { part, color: 0, points: vec![], index: vec![], values: vec![] }
    }
    pub fn triangle(&mut self, p: [[f64; 3]; 3]) {
        let n = self.points.len() as u32;
        self.points.extend(p);
        self.index.extend([n, n + 1, n + 2]);
    }
    pub fn quad(&mut self, p: [[f64; 3]; 4]) {
        let n = self.points.len() as u32;
        self.points.extend(p);
        self.index.extend([n, n + 1, n + 2, n, n + 2, n + 3]);
    }
    /// `line` boyunca `sides` kenarlı, `r` yarıçaplı boru.
    pub fn tube(&mut self, line: &[[f64; 3]], r: f64, sides: u32) {
        let base = self.points.len() as u32;
        for (i, p) in line.iter().enumerate() {
            let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(line.len() - 1)]);
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let plan = hypot(d[0], d[1]);
            let l = hypot(plan, d[2]).max(1e-12);
            // boruya dik iki yön: biri yatay
            let u = if plan > 1e-9 { [d[1] / plan, -d[0] / plan, 0.0] } else { [1.0, 0.0, 0.0] };
            let t = d.map(|v| v / l);
            let v = [u[1] * t[2] - u[2] * t[1], u[2] * t[0] - u[0] * t[2], u[0] * t[1] - u[1] * t[0]];
            for k in 0..sides {
                let w = std::f64::consts::TAU * k as f64 / sides as f64;
                self.points.push([0, 1, 2].map(|i| p[i] + r * (cos(w) * u[i] + sin(w) * v[i])));
            }
        }
        for i in 0..line.len().saturating_sub(1) as u32 {
            for k in 0..sides {
                let (a, b) = (base + i * sides + k, base + i * sides + (k + 1) % sides);
                self.index.extend([a, b, b + sides, a, b + sides, a + sides]);
            }
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    /// yerel koordinatın başlangıcı
    pub origin: [f64; 3],
    /// yolun başındaki istasyon ve boyu; yol yoksa boy 0
    pub road: [f64; 2],
    pub meshes: Vec<Mesh>,
    /// çizimin bir bölümü çok büyük olduğu için serilmedi
    pub partial: bool,
    /// yükseltilen ve altında zemin olmadığı için atlanan yapı
    pub buildings: [u32; 2],
}

impl Scene {
    /// Küçük uçlu: başlangıç (3 f64), yol (2 f64), parça sayısı, eksik imi, yükseltilen ve atlanan yapı (u32); her
    /// parça için tür, renk, nokta, sıra ve değer sayısı (u32), yerel noktalar (f32 × 3), sıralar (u32), değerler (f32). Noktalar f32'de milimetre altında kalsın diye yereldir.
    pub fn encode(&self) -> Vec<u8> {
        let size: usize = self.meshes.iter().map(|m| 20 + 12 * m.points.len() + 4 * (m.index.len() + m.values.len())).sum();
        let mut out = Vec::with_capacity(56 + size);
        self.origin.iter().chain(&self.road).for_each(|v| out.extend(v.to_le_bytes()));
        let [raised, skipped] = self.buildings;
        out.extend([self.meshes.len() as u32, self.partial as u32, raised, skipped].into_iter().flat_map(u32::to_le_bytes));
        for m in &self.meshes {
            let head = [m.part as u32, m.color as u32, m.points.len() as u32, m.index.len() as u32, m.values.len() as u32];
            out.extend(head.into_iter().flat_map(u32::to_le_bytes));
            for p in &m.points {
                (0..3).for_each(|i| out.extend(((p[i] - self.origin[i]) as f32).to_le_bytes()));
            }
            m.index.iter().for_each(|i| out.extend(i.to_le_bytes()));
            m.values.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        out
    }
}

/// Yolun plandaki izi: üçgenler ve onları bulan ızgara.
struct Footprint {
    tris: Vec<[[f64; 2]; 3]>,
    cell: f64,
    cells: HashMap<[i64; 2], Vec<u32>>,
    bounds: [[f64; 2]; 2],
}

fn side(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}
fn bounds<'a>(p: impl Iterator<Item = &'a [f64; 2]>) -> [[f64; 2]; 2] {
    p.fold([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]], |[a, b], p| [[a[0].min(p[0]), a[1].min(p[1])], [b[0].max(p[0]), b[1].max(p[1])]])
}

impl Footprint {
    fn new(quads: &[[[f64; 2]; 4]]) -> Footprint {
        let mut tris = vec![];
        for [a, b, c, d] in quads {
            for t in [[*a, *b, *c], [*a, *c, *d]] {
                let turn = side(t[0], t[1], t[2]);
                if turn.abs() > 1e-9 {
                    tris.push(if turn > 0.0 { t } else { [t[0], t[2], t[1]] });
                }
            }
        }
        let extent = |t: &[[f64; 2]; 3]| {
            let [a, b] = bounds(t.iter());
            (b[0] - a[0]).max(b[1] - a[1])
        };
        let cell = (tris.iter().map(extent).sum::<f64>() / tris.len().max(1) as f64).max(1.0);
        let mut f = Footprint { bounds: bounds(tris.iter().flatten()), tris, cell, cells: HashMap::new() };
        for i in 0..f.tris.len() {
            for c in f.range(bounds(f.tris[i].iter())).collect::<Vec<_>>() {
                f.cells.entry(c).or_default().push(i as u32);
            }
        }
        f
    }
    /// Kutunun değdiği hücreler, izin sınırı içinde.
    fn range(&self, [a, b]: [[f64; 2]; 2]) -> impl Iterator<Item = [i64; 2]> {
        let at = |v: f64| (v / self.cell).floor() as i64;
        let lo = [0, 1].map(|i| at(a[i].max(self.bounds[0][i])));
        let hi = [0, 1].map(|i| at(b[i].min(self.bounds[1][i])));
        (lo[0]..=hi[0]).flat_map(move |x| (lo[1]..=hi[1]).map(move |y| [x, y]))
    }
    /// Kutuya değebilecek üçgenler, bir kez.
    fn near(&self, b: [[f64; 2]; 2], out: &mut Vec<u32>) {
        out.clear();
        if !self.tris.is_empty() && (0..2).all(|i| b[0][i] <= self.bounds[1][i] && b[1][i] >= self.bounds[0][i]) {
            self.range(b).filter_map(|c| self.cells.get(&c)).for_each(|l| out.extend(l));
            out.sort_unstable();
            out.dedup();
        }
    }
    fn covers(&self, p: [f64; 2]) -> bool {
        let c = p.map(|v| (v / self.cell).floor() as i64);
        let inside = |t: &[[f64; 2]; 3]| (0..3).all(|i| side(t[i], t[(i + 1) % 3], p) >= 0.0);
        self.cells.get(&c).is_some_and(|l| l.iter().any(|i| inside(&self.tris[*i as usize])))
    }
}

/// Dışbükey çokgenin `a`→`b` doğrusunun solunda (`sign` 1) ya da sağında (−1) kalan parçası.
fn half(poly: &[[f64; 3]], a: [f64; 2], b: [f64; 2], sign: f64) -> Vec<[f64; 3]> {
    let mut out = vec![];
    for (i, p) in poly.iter().enumerate() {
        let q = poly[(i + 1) % poly.len()];
        let (dp, dq) = (sign * side(a, b, [p[0], p[1]]), sign * side(a, b, [q[0], q[1]]));
        if dp >= 0.0 {
            out.push(*p);
        }
        if dp * dq < 0.0 {
            let f = dp / (dp - dq);
            out.push([0, 1, 2].map(|k| p[k] + (q[k] - p[k]) * f));
        }
    }
    out
}
fn plan_area(p: &[[f64; 3]]) -> f64 {
    let o = p.first().copied().unwrap_or_default();
    let xy = |q: &[f64; 3]| [q[0], q[1]];
    p.windows(2).map(|w| side(xy(&o), xy(&w[0]), xy(&w[1]))).sum::<f64>().abs() / 2.0
}
/// Bundan küçük artık parça çizilmez, m².
const CRUMB: f64 = 1e-7;

/// Çokgenin `t` üçgeni dışında kalan dışbükey parçaları `out`'a eklenir.
fn subtract(poly: Vec<[f64; 3]>, t: &[[f64; 2]; 3], out: &mut Vec<Vec<[f64; 3]>>) {
    let edges = || (0..3).map(|i| (t[i], t[(i + 1) % 3]));
    let common = edges().fold(poly.clone(), |p, (a, b)| if p.is_empty() { p } else { half(&p, a, b, 1.0) });
    if plan_area(&common) < CRUMB {
        return out.push(poly);
    }
    let mut rest = poly;
    for (a, b) in edges() {
        let outside = half(&rest, a, b, -1.0);
        if plan_area(&outside) >= CRUMB {
            out.push(outside);
        }
        rest = half(&rest, a, b, 1.0);
    }
}

/// Zemin; yolun izi çıkarılmış.
fn ground(t: &Tin, hole: &Footprint) -> Mesh {
    let mut m = Mesh::new(Part::Ground);
    m.points = (0..t.m.x.len()).map(|v| t.m.world(v)).collect();
    m.index.reserve(t.m.tri.len());
    let mut near = vec![];
    for k in 0..t.m.triangle_count() {
        let p = t.m.corners(k).map(|v| m.points[v]);
        hole.near(bounds(p.map(|p| [p[0], p[1]]).iter()), &mut near);
        if near.is_empty() {
            m.index.extend(&t.m.tri[3 * k..3 * k + 3]);
            continue;
        }
        let mut pieces = vec![p.to_vec()];
        for i in &near {
            let mut next = vec![];
            pieces.into_iter().for_each(|q| subtract(q, &hole.tris[*i as usize], &mut next));
            pieces = next;
        }
        if pieces.len() == 1 && pieces[0][..] == p {
            m.index.extend(&t.m.tri[3 * k..3 * k + 3]);
            continue;
        }
        for q in pieces {
            let n = m.points.len() as u32;
            m.index.extend((1..q.len() as u32 - 1).flat_map(|i| [n, n + i, n + i + 1]));
            m.points.extend(q);
        }
    }
    m
}

/// `a`–`b` doğrusu ile altındaki (ya da üstündeki) zemin arasındaki düşey yüz.
fn wall(t: &Tin, m: &mut Mesh, a: [f64; 3], b: [f64; 3]) {
    let l = hypot(b[0] - a[0], b[1] - a[1]);
    for w in analysis::ground_line(t, [a[0], a[1]], [b[0], b[1]]).windows(2) {
        if (w[0][1] + w[1][1]).is_nan() {
            continue;
        }
        let at = |d: f64| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * d / l);
        let [p, q] = [w[0], w[1]].map(|g| (at(g[0]), g[1]));
        if (p.0[2] - p.1).abs().max((q.0[2] - q.1).abs()) > 1e-4 {
            m.quad([p.0, q.0, [q.0[0], q.0[1], q.1], [p.0[0], p.0[1], p.1]]);
        }
    }
}

/// Aynı eksen üzerindeki iki çizgi arasına, çizgi boyuyla orantılı eşlenen noktalarla yüzey gerer.
fn loft(m: &mut Mesh, a: &[[f64; 3]], b: &[[f64; 3]]) {
    let shares = |v: &[[f64; 3]]| {
        let mut out = vec![0.0];
        for w in v.windows(2) {
            let d = [0, 1, 2].map(|i| w[1][i] - w[0][i]);
            out.push(out[out.len() - 1] + hypot(hypot(d[0], d[1]), d[2]));
        }
        let total = out[out.len() - 1].max(1e-12);
        out.into_iter().map(|s| s / total).collect::<Vec<_>>()
    };
    let at = |v: &[[f64; 3]], s: &[f64], f: f64| {
        let k = s.partition_point(|x| *x < f).clamp(1, v.len() - 1);
        let g = ((f - s[k - 1]) / (s[k] - s[k - 1]).max(1e-12)).clamp(0.0, 1.0);
        [0, 1, 2].map(|i| v[k - 1][i] + (v[k][i] - v[k - 1][i]) * g)
    };
    let (sa, sb) = (shares(a), shares(b));
    let mut all: Vec<f64> = sa.iter().chain(&sb).copied().collect();
    all.sort_by(f64::total_cmp);
    all.dedup_by(|b, a| *b - *a < 1e-9);
    for w in all.windows(2) {
        m.quad([at(a, &sa, w[0]), at(b, &sb, w[0]), at(b, &sb, w[1]), at(a, &sa, w[1])]);
    }
}

/// Bir kesit, dünya koordinatında.
struct Slice {
    /// soldan sağa kaplama üstü
    top: Vec<[f64; 3]>,
    /// sol ve sağ şeridin dış ve iç kenarı
    lanes: [[[f64; 3]; 2]; 2],
    /// sol ve sağ şev, platformdan dışarı; yanda yüzey yoksa yalnız platform kenarı
    slopes: [Vec<[f64; 3]>; 2],
    cut: [bool; 2],
}
impl Slice {
    fn new(d: &Design, t: &Tin, s: f64) -> Slice {
        let c: CrossSection = cross_section(d, t, s);
        let (at, z, sides) = (d.alignment.at(s), d.profile.z(s), d.sides(s));
        let world = |[o, z]: [f64; 2]| {
            let p = at.aside(o);
            [p[0], p[1], z]
        };
        let hinge = [0, 1].map(|i| {
            let (w, m) = (d.half_width(&sides[i]), sides[i].median);
            [if i == 0 { -w } else { w }, z + sides[i].slope * (w - m)]
        });
        let top = [hinge[0], [-sides[0].median, z], [sides[1].median, z], hinge[1]].map(world).to_vec();
        let lanes = [0, 1].map(|i| {
            let (sign, m) = (if i == 0 { -1.0 } else { 1.0 }, sides[i].median);
            [m + d.used.lanes + sides[i].widening, m].map(|w| world([sign * w, z + sides[i].slope * (w - m)]))
        });
        let slope = |i: usize| {
            let sign = if i == 0 { -1.0 } else { 1.0 };
            let mut line = vec![hinge[i]];
            line.extend(c.design.iter().filter(|p| p[0] * sign > hinge[i][0] * sign + 1e-9));
            if i == 0 {
                line[1..].reverse();
            }
            line
        };
        let lines = [slope(0), slope(1)];
        let cut = [0, 1].map(|i| match c.ends[i] {
            End::Cut => true,
            End::Fill => false,
            // zemine varmayan şev: son noktası platformdan yüksekse kazı
            End::Open => lines[i][lines[i].len() - 1][1] > hinge[i][1],
        });
        Slice { top, lanes, slopes: lines.map(|l| l.into_iter().map(world).collect()), cut }
    }
    fn end(&self, i: usize) -> [f64; 3] {
        self.slopes[i][self.slopes[i].len() - 1]
    }
}

/// Yolun yüzeyleri ve plandaki izi.
fn road(d: &Design, t: &Tin) -> (Vec<Mesh>, Footprint) {
    let l = d.alignment.length;
    let n = (l / SLICE).ceil().clamp(1.0, SLICES) as usize;
    let slices: Vec<Slice> = (0..=n).map(|i| Slice::new(d, t, l * i as f64 / n as f64)).collect();
    let [mut top, mut cut, mut fill] = [Part::Platform, Part::Cut, Part::Fill].map(Mesh::new);
    let mut marks = Mesh { color: 0x00E6_EDF3, ..Mesh::new(Part::Marks) };
    let mut quads = vec![];
    for (at, w) in slices.windows(2).enumerate() {
        // noktaları karşılıklıdır: art arda dilimlerin kenarları tam çakışır
        (0..3).for_each(|k| top.quad([w[0].top[k], w[1].top[k], w[1].top[k + 1], w[0].top[k + 1]]));
        for i in 0..2 {
            // dış kenar kesintisiz; orta, bölünmemiş yolda kesikli ve tektir
            for (k, on) in [(0, true), (1, d.used.median > 0.0 || (i == 0 && at % 2 == 0))] {
                if on {
                    let n = marks.points.len() as u32;
                    marks.points.extend([w[0].lanes[i][k], w[1].lanes[i][k]]);
                    marks.index.extend([n, n + 1]);
                }
            }
        }
        for i in 0..2 {
            let m = if w[0].cut[i] { &mut cut } else { &mut fill };
            if w[0].slopes[i].len() + w[1].slopes[i].len() > 2 {
                loft(m, &double(&w[0].slopes[i]), &double(&w[1].slopes[i]));
            }
            wall(t, m, w[0].end(i), w[1].end(i));
        }
        let p = |s: &Slice, i: usize| [s.end(i)[0], s.end(i)[1]];
        quads.push([p(&w[0], 0), p(&w[0], 1), p(&w[1], 1), p(&w[1], 0)]);
    }
    // yolun iki ucundaki düşey yüz
    for s in [&slices[0], &slices[n]] {
        let line: Vec<[f64; 3]> = s.slopes[0].iter().rev().chain(&s.top[1..3]).chain(&s.slopes[1]).copied().collect();
        line.windows(2).filter(|w| hypot(w[1][0] - w[0][0], w[1][1] - w[0][1]) > 1e-9).for_each(|w| wall(t, &mut fill, w[0], w[1]));
    }
    let lane = d.used.lanes / if d.class.divided { 2.0 } else { 1.0 };
    let off = d.used.median + d.used.lanes - lane / 2.0;
    let mut drive = Mesh::new(Part::Drive);
    let n = (l / DRIVE).ceil().clamp(1.0, DRIVES) as usize;
    drive.points = (0..=n)
        .map(|i| {
            let s = l * i as f64 / n as f64;
            let p = d.alignment.at(s).aside(off);
            [p[0], p[1], d.profile.z(s) + d.sides(s)[1].slope * (off - d.sides(s)[1].median)]
        })
        .collect();
    (vec![top, cut, fill, drive, marks], Footprint::new(&quads))
}
/// Tek noktalı çizgi, iki kez.
fn double(v: &[[f64; 3]]) -> Vec<[f64; 3]> {
    if v.len() == 1 {
        vec![v[0]; 2]
    } else {
        v.to_vec()
    }
}

/// Karşılaştırma.
pub(crate) enum Other<'a> {
    Surface(&'a Tin),
    /// kot ve sınırı; sınır boşsa zeminin kutusu
    Level(f64, &'a [[f64; 2]]),
}

/// Zeminin, karşılaştırılanla arasındaki farkın doğrusal olduğu parçaları.
fn difference(t: &Tin, other: &Other) -> Mesh {
    let mut m = Mesh::new(Part::Difference);
    let (design, ring) = match other {
        Other::Surface(r) => (prism::Design::Surface(r), None),
        Other::Level(z, line) => (prism::Design::Level(*z), Some(*line).filter(|l| l.len() > 2)),
    };
    let o = t.m.origin;
    prism::pieces(t, design, ring, |k, p| {
        let n = m.points.len() as u32;
        let area = |i: usize| side([p[0][0], p[0][1]], [p[i][0], p[i][1]], [p[i + 1][0], p[i + 1][1]]).abs() / 2.0;
        if p.len() < 3 || (1..p.len() - 1).map(area).sum::<f64>() < CRUMB {
            return;
        }
        let c = t.m.corners(k)[0];
        let g = t.m.gradient(k).unwrap_or_default();
        m.index.extend((1..p.len() as u32 - 1).flat_map(|i| [n, n + i, n + i + 1]));
        for v in p {
            m.points.push([v[0] + o[0], v[1] + o[1], t.m.z[c] + g[0] * (v[0] - t.m.x[c]) + g[1] * (v[1] - t.m.y[c])]);
            m.values.push(v[2] as f32);
        }
    });
    m
}

/// `drawing`: çizim, katmanlarının görünürlüğü ve serilmeyecek nesneler ([`pegax_model::Bucket::source`]). `differ`: zeminin
/// karşılaştırılanla farkı da istenir; o zaman zemin kesilmesin diye yol konmaz.
pub(crate) fn scene(
    t: &Tin,
    other: Option<Other>,
    design: Option<&Design>,
    drawing: Option<(&Drawing, &[bool], &HashSet<i32>)>,
    differ: bool,
) -> Scene {
    let design = design.filter(|_| !differ);
    let (mut meshes, hole) = design.map_or_else(|| (vec![], Footprint::new(&[])), |d| road(d, t));
    meshes.insert(0, ground(t, &hole));
    if let Some(o) = other {
        if differ {
            meshes.push(difference(t, &o));
        }
        let mut m = Mesh::new(Part::Reference);
        match o {
            Other::Surface(r) => {
                m.points = (0..r.m.x.len()).map(|v| r.m.world(v)).collect();
                m.index = r.m.tri.clone();
            }
            Other::Level(z, line) => {
                let ([x0, y0, _], [x1, y1, _]) = (t.min, t.max);
                let all = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
                let line = if line.len() > 2 { line } else { &all };
                m.points = line.iter().map(|p| [p[0], p[1], z]).collect();
                m.index = ear_clip(&line.iter().flat_map(|p| [p[0] - x0, p[1] - y0]).collect::<Vec<_>>());
            }
        }
        meshes.push(m);
    }
    let mut s = Scene {
        origin: [t.m.origin[0], t.m.origin[1], t.min[2]],
        road: design.map_or([0.0; 2], |d| [d.start, d.alignment.length]),
        meshes,
        partial: false,
        buildings: [0; 2],
    };
    if let Some(d) = drawing {
        drape(t, d, &hole, &mut s);
    }
    s.meshes.retain(|m| m.part == Part::Drive || !m.index.is_empty());
    s
}

/// Görünür katmanların çizgilerini araziye serer; yolun izine düşen ve arazinin dışında kalan bölümler atlanır.
fn drape(t: &Tin, (d, visible, skip): (&Drawing, &[bool], &HashSet<i32>), hole: &Footprint, s: &mut Scene) {
    let mut total = 0;
    let mut by_color: HashMap<i32, usize> = HashMap::new();
    for b in &d.buckets {
        if !visible.get(b.layer as usize).copied().unwrap_or(d.layers[b.layer as usize].visible) {
            continue;
        }
        let at = *by_color.entry(b.color).or_insert_with(|| {
            s.meshes.push(Mesh { color: b.color, ..Mesh::new(Part::Lines) });
            s.meshes.len() - 1
        });
        let m = &mut s.meshes[at];
        for (q, _) in b.segs.iter().zip(b.source.iter()).filter(|(_, source)| !skip.contains(source)) {
            if total >= DRAPED {
                s.partial = true;
                return;
            }
            total += 1;
            let world = |x: f32, y: f32| [x as f64 + d.origin[0], y as f64 + d.origin[1]];
            let (a, e) = (world(q[0], q[1]), world(q[2], q[3]));
            let l = hypot(e[0] - a[0], e[1] - a[1]);
            for w in analysis::ground_line(t, a, e).windows(2) {
                let on = |g: [f64; 2]| [a[0] + (e[0] - a[0]) * g[0] / l, a[1] + (e[1] - a[1]) * g[0] / l, g[1]];
                let (p, r) = (on(w[0]), on(w[1]));
                if (p[2] + r[2]).is_nan() || hole.covers([(p[0] + r[0]) / 2.0, (p[1] + r[1]) / 2.0]) {
                    continue;
                }
                let n = m.points.len() as u32;
                m.points.extend([p, r]);
                m.index.extend([n, n + 1]);
                total += 1;
            }
        }
    }
}
