//! Dosyadaki güzergâhı yol ayarına çevirir: elemanlardan some noktaları (yarıçap, giriş ve çıkış klotoidi), düşey some noktaları.
//! Çevrilen yol yeniden kurulur ve dosyadaki eleman uçlarıyla karşılaştırılır; tutmayan güzergâh alınmaz.

use crate::{Alignment, Element, LandXml, Profile, Vertex, P3};
use pegax_calc::alignment::{Alignment as Axis, Pi};
use pegax_calc::profile::Pvi;
use pegax_geom::math::{atan2, cos, hypot, sin};
use serde::Serialize;
use std::f64::consts::{PI, TAU};

/// Güzergâhın alınamama nedeni; `s` dosyadaki istasyon.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Obstacle {
    /// elemanların koordinatı yok
    NoPlace,
    /// ardışık iki eleman birleşmiyor; aradaki uzaklık
    Gap { s: f64, distance: f64 },
    /// iki kurbun arasında, aliymana inmeyen klotoid
    SpiralBetween { s: f64 },
    /// klotoid dışında geçiş eğrisi
    SpiralKind { s: f64, name: String },
    /// kurulan yol dosyadakinden bu kadar ayrılıyor
    Deviates { distance: f64 },
    /// elemanlardan yol kurulamıyor
    Unfit,
}

/// Alınan güzergâh için bilinmesi gereken.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Remark {
    /// kurulan yolun dosyadakinden en büyük ayrılığı
    Deviation {
        distance: f64,
    },
    /// dosyada başlangıç istasyonu; yolda 0'dan başlar
    Start {
        s: f64,
    },
    /// istasyon eşitliği var: kırmızı çizgi alınmadı
    Equations,
    NoProfile,
    /// dairesel düşey kurplar aynı boyda parabol alındı
    Circular,
}

/// Bir güzergâh ve kırmızı çizgisi; birden çok kırmızı çizgi ayrı ayrı sayılır.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub name: String,
    pub profile: String,
    /// engel varsa boş
    pub pis: Vec<Pi>,
    pub pvis: Vec<Pvi>,
    pub obstacle: Option<Obstacle>,
    pub remarks: Vec<Remark>,
}

/// Birleşik sayılan uçlar; dosyadaki koordinatlar yuvarlanmış olabilir.
const JOINED: f64 = 0.01;
/// Boyu yok sayılan eleman.
const POINT: f64 = 1e-6;
/// Bildirilmeyen ayrılık ve kabul edilen en büyük ayrılık.
const SILENT: f64 = 0.002;
const ACCEPTED: f64 = 0.1;

type P2 = [f64; 2];
fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}
fn unit(v: P2) -> P2 {
    let l = hypot(v[0], v[1]);
    [v[0] / l, v[1] / l]
}
fn cross(a: P2, b: P2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn dot(a: P2, b: P2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn turn(v: P2, a: f64) -> P2 {
    let (c, s) = (cos(a), sin(a));
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}
fn flat(p: P3) -> P2 {
    [p[0], p[1]]
}

/// Uçları ve merkezi bilinen yay.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Arc {
    pub r: f64,
    /// süpürülen açı, [0, 2π]
    pub angle: f64,
    /// +1 sola
    pub dir: f64,
    /// baştaki ilerleme doğrultusu
    pub u: P2,
}
impl Arc {
    pub fn new(a: P3, b: P3, c: P3, left: Option<bool>) -> Arc {
        let (p, q) = (sub(flat(a), flat(c)), sub(flat(b), flat(c)));
        let sweep = atan2(cross(p, q), dot(p, q));
        let dir = if left.unwrap_or(sweep >= 0.0) { 1.0 } else { -1.0 };
        let mut angle = sweep * dir;
        if angle <= 0.0 {
            angle += TAU;
        }
        // kimi program kurpsuz köşeye boyu 0 olan yay yazar; tam daire değildir
        if hypot(p[0], p[1]) < POINT {
            angle = 0.0;
        }
        let n = unit(p);
        Arc { r: (hypot(p[0], p[1]) + hypot(q[0], q[1])) / 2.0, angle, dir, u: [-n[1] * dir, n[0] * dir] }
    }
}

/// Güzergâhın aliyman ya da kurp parçası.
struct Part {
    a: P2,
    b: P2,
    /// baştaki ve sondaki doğrultu
    u: [P2; 2],
    bend: Option<Bend>,
}
#[derive(Clone, Copy)]
struct Bend {
    c: P2,
    r: f64,
    ls: f64,
    ls2: f64,
    /// klotoidlerle birlikte toplam dönüş
    delta: f64,
    dir: f64,
}

fn line(a: P2, b: P2) -> Option<Part> {
    let u = unit(sub(b, a));
    (hypot(b[0] - a[0], b[1] - a[1]) > POINT).then_some(Part { a, b, u: [u, u], bend: None })
}

/// Eleman boyu.
fn length(e: &Element) -> f64 {
    match e {
        Element::Line([a, b]) => hypot(b[0] - a[0], b[1] - a[1]),
        Element::Curve { a, b, c, r, left } => {
            let arc = Arc::new(*a, *b, *c, *left);
            if hypot(b[0] - a[0], b[1] - a[1]) < POINT {
                0.0
            } else {
                radius(arc.r, *r) * arc.angle
            }
        }
        Element::Spiral { length, .. } => *length,
        Element::Path(p) => p.windows(2).map(|w| hypot(w[1][0] - w[0][0], w[1][1] - w[0][1])).sum(),
    }
}

/// Dosyada yazan yarıçap, koordinatlardan bulunanla tutuyorsa odur; yoksa ölçülen, mm'ye yakınsa mm'ye yuvarlanmış.
fn radius(measured: f64, written: Option<f64>) -> f64 {
    let near = |r: &f64| (r - measured).abs() <= 1e-3 + 1e-6 * measured;
    let rounded = (measured * 1000.0).round() / 1000.0;
    written.filter(near).unwrap_or(if (rounded - measured).abs() < 2e-4 { rounded } else { measured })
}

fn parts(a: &Alignment) -> Result<Vec<Part>, Obstacle> {
    let mut out = vec![];
    let mut s = a.start;
    let mut i = 0;
    let e = &a.elements;
    while i < e.len() {
        let mut entry = None;
        if let Element::Spiral { r, other, .. } = &e[i] {
            if let Some(name) = other {
                return Err(Obstacle::SpiralKind { s, name: name.clone() });
            }
            // giriş klotoidi: aliymandan başlar, ardından yayı gelir
            if r[0].is_finite() || r[1].is_infinite() || !matches!(e.get(i + 1), Some(Element::Curve { .. })) {
                return Err(Obstacle::SpiralBetween { s });
            }
            entry = Some(&e[i]);
            s += length(&e[i]);
            i += 1;
        }
        match &e[i] {
            Element::Line([p, q]) => out.extend(line(flat(*p), flat(*q))),
            Element::Path(p) => out.extend(p.windows(2).filter_map(|w| line(flat(w[0]), flat(w[1])))),
            // güzergâhta tam daire olmaz: uçları aynı yay yer tutar
            Element::Curve { a, b, .. } if entry.is_none() && hypot(b[0] - a[0], b[1] - a[1]) < POINT => {}
            Element::Curve { a, b, c, r, left } => {
                let arc = Arc::new(*a, *b, *c, *left);
                let r = radius(arc.r, *r);
                let exit = match e.get(i + 1) {
                    Some(x @ Element::Spiral { r, other: None, .. }) if r[0].is_finite() && r[1].is_infinite() => Some(x),
                    // aliymana inmeyen klotoid: sonraki turda bildirilir
                    _ => None,
                };
                let ls = |e: Option<&Element>| e.map_or(0.0, length);
                bend(&mut out, [*a, *b, *c], &arc, r, [ls(entry), ls(exit)]);
                if let (Some(x), Some(p)) = (entry, out.iter_mut().rev().find(|p| p.a == flat(*a))) {
                    p.a = flat(x.ends()[0]);
                }
                if let (Some(x), Some(p)) = (exit, out.last_mut()) {
                    p.b = flat(x.ends()[1]);
                    s += length(&e[i]);
                    i += 1;
                }
            }
            Element::Spiral { .. } => return Err(Obstacle::SpiralBetween { s }),
        }
        s += length(&e[i]);
        i += 1;
    }
    if out.is_empty() {
        return Err(Obstacle::NoPlace);
    }
    Ok(out)
}

/// Yay ve klotoidleri; geniş yay parçalara bölünür (some noktası 180°'ye yaklaştıkça uzaklaşır).
fn bend(out: &mut Vec<Part>, [a, b, c]: [P3; 3], arc: &Arc, r: f64, ls: [f64; 2]) {
    let n = (arc.angle / (PI * 0.6)).ceil().max(1.0) as usize;
    let step = arc.angle / n as f64;
    let (a, b, c) = (flat(a), flat(b), flat(c));
    for i in 0..n {
        let (ls, ls2) = (if i == 0 { ls[0] } else { 0.0 }, if i == n - 1 { ls[1] } else { 0.0 });
        let at = |i: usize| turn(sub(a, c), arc.dir * step * i as f64);
        let (p, q) = (at(i), at(i + 1));
        let u = turn(arc.u, arc.dir * step * i as f64);
        let [before, after] = [ls, ls2].map(|l| l / (2.0 * r));
        out.push(Part {
            a: if i == 0 { a } else { [c[0] + p[0], c[1] + p[1]] },
            b: if i == n - 1 { b } else { [c[0] + q[0], c[1] + q[1]] },
            u: [turn(u, -arc.dir * before), turn(u, arc.dir * (step + after))],
            bend: Some(Bend { c, r, ls, ls2, delta: step + before + after, dir: arc.dir }),
        });
    }
}

impl Bend {
    /// Some noktası merkezden: gelen ve giden aliymanlar merkeze `R + p`, `R + p2` uzaktadır.
    fn pi(&self, u: P2) -> P2 {
        let shift = |l: f64| {
            let [_, y] = if l > 0.0 { pegax_calc::alignment::clothoid(l, self.r * l) } else { [0.0, 0.0] };
            self.r + y - self.r * (1.0 - cos(l / (2.0 * self.r)))
        };
        let (d, d2) = (shift(self.ls), shift(self.ls2));
        // merkezin gelen aliymandaki izinden some noktasına
        let along = (d2 - d * cos(self.delta)) / sin(self.delta);
        [self.c[0] + u[1] * d * self.dir + u[0] * along, self.c[1] - u[0] * d * self.dir + u[1] * along]
    }
}

fn convert(a: &Alignment) -> Result<(Vec<Pi>, f64), Obstacle> {
    // birleşmeyen elemanlar
    let mut s = a.start;
    for w in a.elements.windows(2) {
        s += length(&w[0]);
        let (p, q) = (w[0].ends()[1], w[1].ends()[0]);
        let distance = hypot(p[0] - q[0], p[1] - q[1]);
        if distance > JOINED {
            return Err(Obstacle::Gap { s, distance });
        }
    }
    let parts = parts(a)?;
    // önce görünmeyecek kadar küçük kırıklar atlanır; yol tutmazsa hepsi köşe olur
    let mut best: Result<(Vec<Pi>, f64), Obstacle> = Err(Obstacle::Unfit);
    for every in [false, true] {
        let pis = vertices(&parts, every);
        let Ok(axis) = Axis::new(&pis, || 0.0, |_| 0.0) else { continue };
        let distance = deviation(a, &axis);
        if best.as_ref().map_or(true, |b| distance < b.1) {
            best = Ok((pis, distance));
        }
        if distance <= SILENT {
            break;
        }
    }
    best.and_then(|b| if b.1 > ACCEPTED { Err(Obstacle::Deviates { distance: b.1 }) } else { Ok(b) })
}

fn vertices(parts: &[Part], every: bool) -> Vec<Pi> {
    let point = |p: P2| Pi { x: p[0], y: p[1], r: Some(0.0), ls: Some(0.0), ls2: None };
    let mut pis = vec![point(parts[0].a)];
    for (i, p) in parts.iter().enumerate() {
        if let Some(before) = i.checked_sub(1).map(|i| &parts[i]) {
            // teğet birleşmeyen yer köşedir; aynı doğrultudaki aliymanlar tek aliyman olur
            let kink = atan2(cross(before.u[1], p.u[0]), dot(before.u[1], p.u[0])).abs();
            let reach = |p: &Part| hypot(p.b[0] - p.a[0], p.b[1] - p.a[1]);
            if kink > 1e-5 && (every || kink * reach(before).min(reach(p)) > 1e-3) {
                pis.push(point(p.a));
            }
        }
        if let Some(b) = p.bend {
            // dönmeyen kurp some noktası gerektirmez
            if b.delta > 1e-6 {
                let q = b.pi(p.u[0]);
                pis.push(Pi { r: Some(b.r), ls: Some(b.ls), ls2: (b.ls != b.ls2).then_some(b.ls2), ..point(q) });
            }
        }
    }
    pis.push(point(parts[parts.len() - 1].b));
    pis.dedup_by(|b, a| hypot(b.x - a.x, b.y - a.y) < 1e-3 && a.r == Some(0.0) && b.r == Some(0.0));
    pis
}

/// Kurulan yolun, dosyadaki eleman uçlarından en büyük uzaklığı.
fn deviation(a: &Alignment, axis: &Axis) -> f64 {
    let (mut s, mut distance) = (0.0, 0f64);
    for e in &a.elements {
        for (s, p) in [(s, e.ends()[0]), (s + length(e), e.ends()[1])] {
            let q = axis.at(s).p;
            distance = distance.max(hypot(p[0] - q[0], p[1] - q[1]));
        }
        s += length(e);
    }
    distance
}

/// Düşey some noktaları, güzergâhın başından ölçülerek. Bakışımsız kurp, tepesinde birleşen iki parabol olduğundan iki some
/// noktasıyla aynen yazılır.
fn vertical(p: &Profile, start: f64) -> Vec<Pvi> {
    let mut v: Vec<Vertex> = p.vertices.clone();
    v.sort_by(|a, b| a.s.total_cmp(&b.s));
    v.dedup_by(|b, a| b.s - a.s < 1e-3);
    let mut out = vec![];
    let mut add = |s: f64, z: f64, l: f64| out.push(Pvi { s: s - start, z, l: Some(l) });
    for (i, c) in v.iter().enumerate() {
        if i == 0 || i == v.len() - 1 {
            add(c.s, c.z, 0.0);
            continue;
        }
        let grade = |a: &Vertex, b: &Vertex| (b.z - a.z) / (b.s - a.s);
        let (g1, g2) = (grade(&v[i - 1], c), grade(c, &v[i + 1]));
        let [mut l1, mut l2] = c.l;
        if let (Some(r), true) = (c.r, l1 + l2 == 0.0) {
            (l1, l2) = (r * (g2 - g1).abs() / 2.0, r * (g2 - g1).abs() / 2.0);
        }
        if (l1 - l2).abs() < 1e-6 {
            add(c.s, c.z, l1 + l2);
        } else {
            add(c.s - l1 / 2.0, c.z - g1 * l1 / 2.0, l1);
            add(c.s + l2 / 2.0, c.z + g2 * l2 / 2.0, l2);
        }
    }
    out
}

impl LandXml {
    /// Dosyadaki güzergâhlar, dosya sırasıyla.
    pub fn routes(&self) -> Vec<Route> {
        let mut out = vec![];
        for a in &self.alignments {
            let axis = convert(a);
            let none = Profile::default();
            let known: Vec<&Profile> = a.profiles.iter().filter(|p| p.vertices.len() > 1).collect();
            for p in if known.is_empty() { vec![&none] } else { known } {
                let mut r =
                    Route { name: a.name.clone(), profile: p.name.clone(), pis: vec![], pvis: vec![], obstacle: None, remarks: vec![] };
                match &axis {
                    Err(e) => r.obstacle = Some(e.clone()),
                    Ok((pis, distance)) => {
                        r.pis = pis.clone();
                        if *distance > SILENT {
                            r.remarks.push(Remark::Deviation { distance: *distance });
                        }
                        if a.start.abs() > 0.005 {
                            r.remarks.push(Remark::Start { s: a.start });
                        }
                        if p.vertices.is_empty() {
                            r.remarks.push(Remark::NoProfile);
                        } else if a.equations {
                            r.remarks.push(Remark::Equations);
                        } else {
                            r.pvis = vertical(p, a.start);
                            if p.vertices.iter().any(|v| v.r.is_some()) {
                                r.remarks.push(Remark::Circular);
                            }
                        }
                    }
                }
                // aynı güzergâhı iki kez yazan programlar var
                if !out.contains(&r) {
                    out.push(r);
                }
            }
        }
        out
    }
}
