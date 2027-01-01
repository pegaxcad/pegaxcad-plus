//! Yüzeyin görünüşü (eğri, kot yazısı, boyama) ve denetimi: sorun listesi, önizlenen düzeltme, kontrol ölçüsüyle karşılaştırma.

use crate::edit::{surface_of, Replay};
use crate::{Contours, Edit, Ground, Shade, Style, Terrain, Tool};
use pegax_geom::math::{atan2, hypot, to_degrees};
use pegax_model::drawing::{DrawLayer, Fill, Runs, TextItem};
use pegax_model::Drawing;
use pegax_tin::analysis::{self, Contour};
use pegax_tin::repair::{repair, suspects, Fix, Options, Place};
use pegax_tin::surface::{self, Quality};
use pegax_tin::{prism, shape, Tin};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

type P2 = [f64; 2];

/// Bindirmenin katmanları (çizim sırası) ve renkleri.
const LAYERS: [(&str, u32); 5] =
    [("üçgen", 0xFF3E_5C6B), ("sorun", 0xFF7A_2E2E), ("ara eğri", 0xFF9A_7445), ("ana eğri", 0xFFE8_B062), ("sivri nokta", 0xFFFF_5C5C)];
/// Boyamadan sonra gelir.
const HALF: (&str, u32) = ("yarım eğri", 0xFF6E_5536);
const TRIANGLE: u32 = 0;
const PROBLEM: u32 = 1;
const MINOR: u32 = 2;
const MAJOR: u32 = 3;
const SPIKE: u32 = 4;
/// Boyamanın katmanı ilk sınıfta budur; sınıflar sırayla sürer.
const SHADE: u32 = 5;
/// Boyamanın opaklığı: altındaki çizim okunur kalır.
const SHADE_ALPHA: u32 = 0x8C00_0000;
pub(crate) const SLOPE_COLORS: [u32; 4] = [0x3A_4350, 0x6D_5C3C, 0xB2_7D2C, 0xFF_C04D];
/// Düz; kuzeyden saat yönünde. Karşı yönler renkçe de karşıttır (kuzey soğuk, güney sıcak).
pub(crate) const ASPECT_COLORS: [u32; 9] =
    [0x5A_6470, 0x3F_6FD9, 0x2F_A3C7, 0x2F_B58A, 0x8D_B53A, 0xE0_B030, 0xE0_7838, 0xCC_4A6A, 0x8A_55C8];
/// Alçaktan yükseğe.
const LEVEL_COLORS: [u32; 8] = [0x2B_6CB0, 0x2F_A3A0, 0x3F_A85A, 0x8D_B53A, 0xD9_C04A, 0xE0_9038, 0xB8_6B3A, 0xD8_D4CE];
/// Üçgen köşesine yazılan kot, en çok.
const MAX_LEVELS: usize = 20_000;

/// Kot boyamasının bir bandı.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Band {
    pub from: f64,
    pub to: f64,
    /// `0xRRGGBB`
    pub color: u32,
    /// plan alanı, m²
    pub area: f64,
}

/// Bantların sınırları: yuvarlak aralıklı, en çok sekiz bant.
fn steps(t: &Tin) -> Vec<f64> {
    let (lo, hi) = (t.min[2], t.max[2]);
    let range = hi - lo;
    if range.is_nan() || range <= 1e-6 {
        return vec![lo, lo + 1.0];
    }
    let tens = pegax_geom::math::pow(10.0, (pegax_geom::math::ln(range) / std::f64::consts::LN_10).floor() - 1.0);
    let step = [1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 25.0, 50.0]
        .into_iter()
        .map(|k| k * tens)
        .find(|s| (hi / s).ceil() - (lo / s).floor() <= LEVEL_COLORS.len() as f64)
        .unwrap_or(range);
    let first = (lo / step).floor() as i64;
    let count = ((hi / step).ceil() as i64 - first).max(1);
    (0..=count).map(|k| (first + k) as f64 * step).collect()
}
fn band_color(k: usize, count: usize) -> u32 {
    LEVEL_COLORS[if count < 2 { 0 } else { (k * (LEVEL_COLORS.len() - 1) + (count - 1) / 2) / (count - 1) }]
}
/// Üçgenin iki kot arasındaki parçası (yerel x, y, z).
fn slice(p: [[f64; 3]; 3], lo: f64, hi: f64) -> Vec<[f64; 3]> {
    let cut = |list: &[[f64; 3]], keep: &dyn Fn(f64) -> f64| {
        let mut out = vec![];
        for i in 0..list.len() {
            let (a, b) = (list[i], list[(i + 1) % list.len()]);
            let (da, db) = (keep(a[2]), keep(b[2]));
            if da >= 0.0 {
                out.push(a);
            }
            if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                let f = da / (da - db);
                out.push([0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * f));
            }
        }
        out
    };
    let up = cut(&p, &|z| z - lo);
    if up.len() < 3 {
        return vec![];
    }
    let both = cut(&up, &|z| hi - z);
    if both.len() < 3 {
        vec![]
    } else {
        both
    }
}
fn banded(t: &Tin, mut f: impl FnMut(usize, &[[f64; 3]])) -> Vec<f64> {
    let s = steps(t);
    for k in 0..t.m.triangle_count() {
        let p = t.m.corners(k).map(|v| [t.m.x[v], t.m.y[v], t.m.z[v]]);
        let (lo, hi) = (p[0][2].min(p[1][2]).min(p[2][2]), p[0][2].max(p[1][2]).max(p[2][2]));
        for i in 0..s.len() - 1 {
            // tam sınırdaki düz üçgen bir kez sayılır
            if (hi > s[i] && lo < s[i + 1]) || (lo == hi && lo == s[i]) {
                let q = slice(p, s[i], s[i + 1]);
                if q.len() > 2 {
                    f(i, &q);
                }
            }
        }
    }
    s
}
pub(crate) fn bands(t: &Tin) -> Vec<Band> {
    let mut area = [0.0; 64];
    let s = banded(t, |i, q| {
        let o = q[0];
        area[i] += (1..q.len() - 1)
            .map(|k| ((q[k][0] - o[0]) * (q[k + 1][1] - o[1]) - (q[k + 1][0] - o[0]) * (q[k][1] - o[1])).abs() / 2.0)
            .sum::<f64>();
    });
    let n = s.len() - 1;
    (0..n).map(|k| Band { from: s[k], to: s[k + 1], color: band_color(k, n), area: area[k] }).collect()
}

/// Gizlenen yerler dışındaki yüzey.
pub(crate) fn shown(g: &Arc<Ground>, hide: &[Vec<P2>]) -> Option<Arc<Ground>> {
    if hide.iter().all(|h| h.len() < 3) {
        return Some(g.clone());
    }
    let mut s = surface_of(&g.tin.m);
    for h in hide.iter().filter(|h| h.len() > 2) {
        s = shape::clip(&s, h, false);
    }
    let tin = Arc::new(Tin::new(s.to_tin()?));
    Some(Arc::new(Ground { tin, duplicates: 0, failed_breaklines: 0, skipped: vec![], fixed: g.fixed.clone() }))
}

pub(crate) fn contours(t: &Tin, style: &Style) -> Contours {
    let range = t.max[2] - t.min[2];
    let interval = style.interval.unwrap_or_else(|| analysis::suggest_interval(range));
    let mut lines = analysis::contours(t, interval, analysis::MAX_SEGMENTS);
    let segments: usize = lines.iter().map(|c| c.points.len() - 1).sum();
    let too_many = segments > analysis::MAX_SEGMENTS || interval > 0.0 && range / interval > analysis::MAX_LEVELS;
    let every = style.major.max(1) as i64;
    if every != 5 {
        lines.iter_mut().for_each(|c| c.major = (c.level / interval).round() as i64 % every == 0);
    }
    let mut half = if style.half && !too_many { halves(t, interval, style.half_gap) } else { vec![] };
    if style.smooth > 0 && !too_many {
        // yarım eğri komşularına yarım aralık uzaktır; ortak bant ikisini de ayırır
        let step = if half.is_empty() { interval } else { interval / 2.0 };
        lines = shape::smooth(t, &lines, step, style.smooth.min(4));
        half = shape::smooth(t, &half, step, style.smooth.min(4));
    }
    let labels = if style.labels { labels(t, &lines, style) } else { vec![] };
    Contours { interval, lines, half, too_many, labels }
}
/// Ara eğrileri `gap`'ten seyrek düşen (eğimi az) üçgenlerde, aralığın ortasındaki kotlar.
fn halves(t: &Tin, interval: f64, gap: f64) -> Vec<Contour> {
    let s = surface_of(&t.m);
    let limit = interval / gap.max(1e-3);
    let mild = s.keep(|k| t.m.gradient(k).is_some_and(|g| hypot(g[0], g[1]) < limit));
    let Some(m) = mild.to_tin() else { return vec![] };
    let mut out = analysis::contours(&Tin::new(m), interval / 2.0, analysis::MAX_SEGMENTS);
    out.retain(|c| (c.level / (interval / 2.0)).round() as i64 % 2 != 0);
    out.iter_mut().for_each(|c| c.major = false);
    out
}

fn text(x: f64, y: f64, height: f64, rot_deg: f64, text: String, color: u32, layer: u32) -> TextItem {
    TextItem {
        x,
        y,
        height,
        rot_deg,
        text,
        color: color as i32,
        layer,
        h_align: 1,
        v_align: 1,
        width_factor: 1.0,
        oblique_deg: 0.0,
        mtext: false,
        wrap_width: 0.0,
        line_spacing: 1.0,
        fit_width: 0.0,
        para_first: None,
        para_left: None,
        para_align: None,
        para_height: None,
        para_color: None,
        serif: false,
        runs: None,
        font: None,
        columns: None,
        source: -1,
        level: 0,
    }
}
/// 955, 955.5, 955.25
fn short(z: f64) -> String {
    ((z * 1000.0).round() / 1000.0).to_string()
}

/// Ana eğrilerin kot yazıları: eğrinin ortasında ya da `label_gap` arayla, eğri yönünde, okunur (soldan sağa) durur. Kısa eğriye
/// yazılmaz.
fn labels(t: &Tin, contours: &[Contour], style: &Style) -> Vec<TextItem> {
    let auto = (hypot(t.max[0] - t.min[0], t.max[1] - t.min[1]) / 250.0).clamp(0.05, 50.0);
    let height = if style.label_height > 0.0 { style.label_height } else { auto };
    let color = style.colors[1].map_or(LAYERS[MAJOR as usize].1, |c| 0xFF00_0000 | c);
    let mut out = vec![];
    for c in contours.iter().filter(|c| c.major) {
        let length = analysis::path_length(&c.points);
        if length < 12.0 * height {
            continue;
        }
        let n = if style.label_gap > 0.0 { ((length / style.label_gap.max(12.0 * height)) as usize).max(1) } else { 1 };
        for k in 0..n {
            let ([x, y], [mut ux, mut uy]) = analysis::point_at(&c.points, length * (k as f64 + 0.5) / n as f64);
            if ux < 0.0 {
                (ux, uy) = (-ux, -uy);
            }
            out.push(text(x, y, height, to_degrees(atan2(uy, ux)), short(c.level), color, MAJOR));
        }
    }
    out
}

pub(crate) fn overlay(origin: P2, t: &Tin, shown: Option<&Tin>, c: &Contours, q: Option<&Quality>, style: &Style) -> Drawing {
    let nothing = Tin::default();
    let shown = shown.unwrap_or(&nothing);
    let own = |k: usize| style.colors[k].map(|c| 0xFF00_0000 | c);
    let bands = if style.shade == Shade::Level { bands(shown) } else { vec![] };
    let shades: Vec<u32> = match style.shade {
        Shade::None => vec![],
        Shade::Slope => SLOPE_COLORS.to_vec(),
        Shade::Aspect => ASPECT_COLORS.to_vec(),
        Shade::Level => bands.iter().map(|b| b.color).collect(),
    };
    let half = SHADE + shades.len() as u32;
    let layer = |(i, (name, color)): (usize, (&str, u32))| {
        // ara, ana, yarım
        let k = [MINOR, MAJOR, half].iter().position(|l| *l as usize == i);
        DrawLayer {
            name: name.into(),
            color: k.and_then(own).unwrap_or(color) as i32,
            visible: true,
            lineweight: k.map_or(0, |k| style.weights[k] as i32),
            count: 0,
            locked: false,
        }
    };
    let all = LAYERS.into_iter().chain(shades.iter().map(|c| ("boyama", 0xFF00_0000 | c))).chain([HALF]);
    let layers: Vec<DrawLayer> = all.enumerate().map(layer).collect();
    let local = |p: P2| [(p[0] - origin[0]) as f32, (p[1] - origin[1]) as f32];
    let vertex = |t: &Tin, v: usize| local([t.m.world(v)[0], t.m.world(v)[1]]);
    let segment = |a: [f32; 2], b: [f32; 2]| [a[0], a[1], b[0], b[1]];
    let of = |list: &[Contour], major: bool| {
        let lines = list.iter().filter(|c| c.major == major);
        lines.flat_map(|c| c.points.windows(2)).map(|w| segment(local(w[0]), local(w[1]))).collect::<Vec<_>>()
    };
    let mut lines = vec![(MINOR, of(&c.lines, false)), (MAJOR, of(&c.lines, true)), (half, of(&c.half, false))];
    if style.triangles {
        lines.insert(
            0,
            (TRIANGLE, shown.m.edges().iter().map(|[a, b]| segment(vertex(shown, *a as usize), vertex(shown, *b as usize))).collect()),
        );
    }
    let mut d = Drawing::from_lines(origin, layers, lines);
    d.texts.clone_from(&c.labels);
    if style.vertex_levels {
        let m = &shown.m;
        // yazı, köşelerin ortalama aralığına sığar
        let height = 0.12 * (m.plan_area() / m.x.len().max(1) as f64).sqrt();
        for v in 0..m.x.len().min(MAX_LEVELS) {
            let [x, y, z] = m.world(v);
            d.texts.push(text(x, y, height, 0.0, format!("{z:.2}"), LAYERS[TRIANGLE as usize].1 | 0x0040_4040, TRIANGLE));
        }
    }
    let tri = |t: &Tin, k: usize| {
        let [a, b, c] = t.m.corners(k).map(|v| vertex(t, v));
        [a[0], a[1], b[0], b[1], c[0], c[1]]
    };
    let mut fill = |layer: u32, color: u32, tris: Vec<[f32; 6]>| {
        let source = Runs::single(-1, tris.len() as u32);
        d.fills.push(Fill { layer, color: color as i32, solid: true, keep: true, tris, source, level: 0 });
    };
    let mut classes = vec![vec![]; shades.len()];
    if style.shade == Shade::Level && !bands.is_empty() {
        let o = shown.m.origin;
        banded(shown, |i, q| {
            let p: Vec<[f32; 2]> = q.iter().map(|p| local([p[0] + o[0], p[1] + o[1]])).collect();
            classes[i].extend((1..p.len() - 1).map(|k| [p[0][0], p[0][1], p[k][0], p[k][1], p[k + 1][0], p[k + 1][1]]));
        });
    } else {
        for k in 0..if shades.is_empty() { 0 } else { shown.m.triangle_count() } {
            let s = shown.m.slope_at(k);
            let i = if style.shade == Shade::Slope { analysis::slope_class(s[0]) } else { analysis::aspect_class(s) };
            classes[i].push(tri(shown, k));
        }
    }
    for (i, (tris, c)) in classes.into_iter().zip(&shades).enumerate().filter(|(_, (t, _))| !t.is_empty()) {
        fill(SHADE + i as u32, SHADE_ALPHA | c, tris);
    }
    if let Some(q) = q {
        let mut bad: Vec<usize> = [&q.long_edge, &q.thin, &q.steep].into_iter().flatten().copied().collect();
        bad.sort_unstable();
        bad.dedup();
        fill(PROBLEM, LAYERS[PROBLEM as usize].1, bad.into_iter().map(|k| tri(t, k)).collect());
        for v in &q.spikes {
            let [x, y, _] = t.m.world(*v);
            d.points.xy.push([x, y]);
            d.points.layer.push(SPIKE);
        }
    }
    d
}

// --- denetim

/// Listede gezilen sorun.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    /// `long`, `thin`, `spike`, `steep`, `flat`, `doubt`
    pub kind: &'static str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// şüpheli kotta komşuların beklediği kot
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected: Option<f64>,
    /// şüpheli kotta ölçeğin katı
    #[serde(skip_serializing_if = "Option::is_none")]
    pub times: Option<f64>,
    /// şüpheli kotta `inside`, `edge`, `breakline`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<&'static str>,
}

/// Otomatik düzeltmenin seçimleri.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Repair {
    /// dış kenar sınırı, m; 0: kenarların ortancasının altı katı
    pub long: f64,
    pub trim: bool,
    pub spikes: bool,
    pub flat: bool,
    pub ridge: bool,
    pub thin: bool,
    pub angle: f64,
}
impl Default for Repair {
    fn default() -> Self {
        Repair { long: 0.0, trim: true, spikes: true, flat: true, ridge: true, thin: true, angle: surface::MIN_ANGLE_DEG }
    }
}

/// Sayılarla yüzey; önizlemenin öncesi ve sonrası.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub triangles: usize,
    pub vertices: usize,
    pub area: f64,
    pub long: usize,
    pub thin: usize,
    pub spikes: usize,
    pub steep: usize,
    pub flat: usize,
}

/// Uygulanmamış düzeltme: yapılacaklar, sonucu ve hacme etkisi.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub edits: Vec<Edit>,
    pub before: Count,
    pub after: Count,
    /// iki yüzeyin ortak alanında eksilen ve artan hacim, m³
    pub cut: f64,
    pub fill: f64,
    /// kullanılan dış kenar sınırı
    pub long: f64,
    /// sonuçta kapanmayan yerler: dıştan kesilen üçgenler, en çok 5000
    pub gone: Vec<[[f64; 2]; 3]>,
}

/// Yüzeyin kontrol ölçüsüyle farkı (ölçü − yüzey), m.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Compared {
    pub count: usize,
    /// yüzeyin dışında kalan nokta
    pub outside: usize,
    pub mean: f64,
    pub rms: f64,
    /// mutlak değerce en büyük fark ve noktanın sırası
    pub max: f64,
    pub worst: Option<usize>,
    /// noktaların farkları; dışarıdakinde `None`
    pub differences: Vec<Option<f64>>,
}

fn count(s: &surface::Surface, angle: f64) -> (Count, Quality) {
    let q = surface::inspect(s, surface::LONG_FACTOR, angle);
    let n = Count {
        triangles: s.tri.len(),
        vertices: s.x.len(),
        area: s.plan_area(),
        long: q.long_edge.len(),
        thin: q.thin.len(),
        spikes: q.spikes.len(),
        steep: q.steep.len(),
        flat: q.flat.len(),
    };
    (n, q)
}

fn edit_of(f: Fix) -> Edit {
    let at = |tool, p: P2| Edit { tool, x: p[0], y: p[1], z: None, to: vec![], auto: true };
    match f {
        Fix::Trim(l) => Edit { z: Some(l), ..at(Tool::Trim, [0.0; 2]) },
        Fix::Drop(p) => at(Tool::RemoveVertex, p),
        Fix::Flip(p) => at(Tool::Flip, p),
        Fix::Add(p) => Edit { z: Some(p[2]), ..at(Tool::AddPoint, [p[0], p[1]]) },
        Fix::Remove(p) => at(Tool::RemoveTriangle, p),
    }
}

impl Terrain {
    /// Yüzeyin dış ve iç sınır halkaları (seçilince kalın çizilir).
    pub fn outlines(&self, id: Option<u32>) -> Option<Vec<Vec<[f64; 2]>>> {
        Some(pegax_tin::shape::outlines(&surface_of(&self.grounded(id)?.tin.m)))
    }

    /// Yüzeyin bütün sorunları; şüpheli kotlar en şüpheliden başlar (en çok `doubts`).
    pub fn problems(&self, id: Option<u32>, angle: f64, doubts: usize) -> Option<Vec<Problem>> {
        let g = self.grounded(id)?;
        let s = surface_of(&g.tin.m);
        let q = count(&s, angle).1;
        let plain = |kind, p: [f64; 3]| Problem { kind, x: p[0], y: p[1], z: p[2], expected: None, times: None, place: None };
        let middle = |t: &usize| {
            let v = s.tri[*t].map(|v| v as usize);
            [&s.x, &s.y, &s.z].map(|c| (c[v[0]] + c[v[1]] + c[v[2]]) / 3.0)
        };
        let mut out: Vec<Problem> = vec![];
        for (kind, list) in [("long", &q.long_edge), ("thin", &q.thin), ("steep", &q.steep), ("flat", &q.flat)] {
            out.extend(list.iter().map(|t| plain(kind, middle(t))));
        }
        out.extend(q.spikes.iter().map(|v| plain("spike", [s.x[*v], s.y[*v], s.z[*v]])));
        let far = suspects(&s, &g.fixed).into_iter().filter(|s| s.times > 6.0 && (s.at[2] - s.expected).abs() > 0.05);
        out.extend(far.take(doubts).map(|s| Problem {
            expected: Some(s.expected),
            times: Some(s.times),
            place: Some(match s.place {
                Place::Inside => "inside",
                Place::Edge => "edge",
                Place::Breakline => "breakline",
            }),
            ..plain("doubt", s.at)
        }));
        Some(out)
    }
    /// Otomatik düzeltmeyi dener; hiçbir şey değişmez.
    pub fn propose(&self, id: Option<u32>, r: &Repair) -> Option<Proposal> {
        let g = self.grounded(id)?;
        let s = surface_of(&g.tin.m);
        let long = if !r.trim {
            0.0
        } else if r.long > 0.0 {
            r.long
        } else {
            surface::LONG_FACTOR * median_edge(&g.tin)
        };
        let o = Options { long, spikes: r.spikes, flat: r.flat, ridge: r.ridge, thin: r.thin, angle: r.angle };
        let edits: Vec<Edit> = repair(&s, &g.fixed, &o).1.into_iter().map(edit_of).collect();
        // sonuç, uygulanınca izlenecek yoldan bulunur
        let after = Replay::default().run(&g.tin, &g.fixed, &edits)?;
        let v = prism::volume(&g.tin, prism::Design::Surface(&after.tin), None);
        Some(Proposal {
            before: count(&s, r.angle).0,
            after: count(&surface_of(&after.tin.m), r.angle).0,
            edits,
            cut: v.cut,
            fill: v.fill,
            long,
            gone: outside(&g.tin, &after.tin),
        })
    }
    /// Sadeleştirilmiş yüzey ve gerçek en büyük düşey sapma.
    pub fn simplified(&self, id: Option<u32>, most: f64) -> Option<(Tin, f64)> {
        let g = self.grounded(id)?;
        let (s, far) = shape::simplify(&surface_of(&g.tin.m), most, &g.fixed)?;
        Some((Tin::new(s.to_tin()?), far))
    }
    pub fn compare(&self, id: Option<u32>, points: &[[f64; 3]]) -> Option<Compared> {
        let t = self.surface(id)?;
        let mut c = Compared { count: points.len(), ..Default::default() };
        c.differences = points.iter().map(|p| Some(p[2] - t.z_at(p[0], p[1])).filter(|d| !d.is_nan())).collect();
        let known: Vec<(usize, f64)> = c.differences.iter().enumerate().filter_map(|(i, d)| Some((i, (*d)?))).collect();
        c.outside = points.len() - known.len();
        if !known.is_empty() {
            let n = known.len() as f64;
            c.mean = known.iter().map(|d| d.1).sum::<f64>() / n;
            c.rms = (known.iter().map(|d| d.1 * d.1).sum::<f64>() / n).sqrt();
            let worst = known.iter().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()));
            (c.worst, c.max) = worst.map_or((None, 0.0), |w| (Some(w.0), w.1));
        }
        Some(c)
    }
    /// Tıklanan yerden su yolu (x, y, z).
    pub fn water(&self, id: Option<u32>, x: f64, y: f64) -> Vec<[f64; 3]> {
        self.surface(id).map_or(vec![], |t| shape::descend(&t, x, y))
    }
    /// Seçili zeminin çizilen eğrileri: ara ve ana, sonra yarım; ve kot yazıları.
    pub fn contour_lines(&self) -> Option<(Vec<Contour>, Vec<Contour>, Vec<TextItem>)> {
        let w = crate::lock(&self.work);
        let crate::Value::Contours(Some(c)) = w.graph.get(w.n.contours) else { return None };
        Some((c.lines.clone(), c.half.clone(), c.labels.clone()))
    }
}
/// `t`'nin, ağırlık merkezi `after`'ın dışında kalan üçgenleri.
fn outside(t: &Tin, after: &Tin) -> Vec<[[f64; 2]; 3]> {
    let m = &t.m;
    let corners = m.tri.chunks_exact(3).map(|c| [0, 1, 2].map(|k| [m.x[c[k] as usize] + m.origin[0], m.y[c[k] as usize] + m.origin[1]]));
    corners.filter(|c| after.z_at((c[0][0] + c[1][0] + c[2][0]) / 3.0, (c[0][1] + c[1][1] + c[2][1]) / 3.0).is_nan()).take(5000).collect()
}
/// Dış kenar sınırı önerisi: ortanca kenarın [`surface::LONG_FACTOR`] katı, okunur bir sayıya yuvarlanmış.
pub fn suggested_edge(t: &Tin) -> f64 {
    let v = surface::LONG_FACTOR * median_edge(t);
    let step = pegax_geom::math::pow(10.0, v.max(1e-3).log10().floor()) / 2.0;
    (v / step).ceil() * step
}
fn median_edge(t: &Tin) -> f64 {
    let m = &t.m;
    let mut l: Vec<f64> =
        m.edges().iter().map(|[a, b]| (*a as usize, *b as usize)).map(|(a, b)| hypot(m.x[a] - m.x[b], m.y[a] - m.y[b])).collect();
    l.sort_unstable_by(f64::total_cmp);
    l.get(l.len() / 2).copied().unwrap_or(0.0)
}
