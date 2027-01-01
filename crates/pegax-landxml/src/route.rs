//! Dosyadaki güzergâhı yol ayarına çevirir: elemanlardan some noktaları (yarıçap, giriş ve çıkış klotoidi), düşey some noktaları.
//! Çevrilen yol yeniden kurulur ve dosyadaki eleman uçlarıyla karşılaştırılır; tutmayan güzergâh alınmaz.

use crate::{Alignment, Element, LandXml, Profile, Vertex, P3};
use pegax_calc::alignment::{clothoid, compound, Alignment as Axis, Pi};
use pegax_calc::profile::Pvi;
use pegax_calc::station::{self, Equation};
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
    /// klotoid aliymana inmiyor ve aynı yöne dönen bir kurpla da sürmüyor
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
    /// istasyon eşitliği tutarsız ya da istasyonlar yolun başından azalıyor: eşitliksiz alındı
    Equations,
    NoProfile,
    /// kurpların deveri dosyadan alındı; geçiş boyları tasarım hızından bulunur
    Superelevation,
    /// dosyadaki deverlerden bu kadarının yerinde kurp yok; alınmadı
    SuperelevationUnplaced {
        count: usize,
    },
    /// dairesel düşey kurplar aynı boyda parabol alındı
    Circular,
}

/// Bir güzergâh ve kırmızı çizgisi; birden çok kırmızı çizgi ayrı ayrı sayılır.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub name: String,
    pub profile: String,
    /// başlangıç istasyonu; `pvis` buna göredir
    pub start: f64,
    /// güzergâhın içindeki istasyon eşitlikleri
    pub equations: Vec<Equation>,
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
    /// some noktası; dönmeyen kurpta yok
    bend: Option<Pi>,
}

fn line(a: P2, b: P2) -> Option<Part> {
    let u = unit(sub(b, a));
    (hypot(b[0] - a[0], b[1] - a[1]) > POINT).then_some(Part { a, b, u: [u, u], bend: None })
}

/// Eleman boyu.
pub(crate) fn length(e: &Element) -> f64 {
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

/// Ara klotoidin bir yanına verilen en büyük yay: some noktası 180°'ye yaklaştıkça uzaklaşır.
const SIDE: f64 = PI * 0.3;
/// Tek dairenin bir some noktasına verilen en büyük yayı.
const WIDEST: f64 = PI * 0.6;

/// Klotoidlerle art arda bağlı, aynı yöne dönen daireler.
struct Chain {
    /// merkez, yarıçap ve yay
    arcs: Vec<(P2, Arc)>,
    /// daire başları ve son dairenin sonu
    ends: Vec<[P2; 2]>,
    /// ardışık daireler arasındaki klotoid boyları
    links: Vec<f64>,
    /// giriş ve çıkış klotoidi: boyu ve aliymandaki ucu
    entry: Option<(f64, P2)>,
    exit: Option<(f64, P2)>,
}

/// Klotoidin sonundaki, boyu sıfır daire: iki klotoid yaysız birleşebilir.
fn no_arc(b: P3, pi: P3, r: f64, left: bool) -> (P2, Arc) {
    let (dir, u) = (if left { 1.0 } else { -1.0 }, unit(sub(flat(b), flat(pi))));
    ([b[0] - u[1] * dir * r, b[1] + u[0] * dir * r], Arc { r, angle: 0.0, dir, u })
}

/// `i`'den başlayan kurp; ardındaki elemanın sırasını da verir.
fn chain(e: &[Element], mut i: usize, mut s: f64) -> Result<(Chain, usize), Obstacle> {
    let mut c = Chain { arcs: vec![], ends: vec![], links: vec![], entry: None, exit: None };
    let known = |e: &Element, s: f64| match e {
        Element::Spiral { other: Some(name), .. } => Err(Obstacle::SpiralKind { s, name: name.clone() }),
        _ => Ok(()),
    };
    // yaysız birleşen klotoidin ucundaki daire
    let mut tip = None;
    let mut left = None;
    if let Element::Spiral { a, b, pi, length, r, left: l, .. } = &e[i] {
        known(&e[i], s)?;
        if r[0].is_finite() || r[1].is_infinite() {
            return Err(Obstacle::SpiralBetween { s });
        }
        (c.entry, tip, left) = (Some((*length, flat(*a))), Some((*b, *pi, r[1])), Some(*l));
        s += length;
        i += 1;
    }
    loop {
        let at = s;
        match e.get(i) {
            Some(Element::Curve { a, b, c: center, r, left: l }) => {
                let mut arc = Arc::new(*a, *b, *center, *l);
                arc.r = radius(arc.r, *r);
                if hypot(b[0] - a[0], b[1] - a[1]) < POINT {
                    // zincirin içindeki sıfır boylu yay
                    arc.angle = 0.0;
                }
                c.arcs.push((flat(*center), arc));
                c.ends.push([flat(*a), flat(*b)]);
                s += length(&e[i]);
                i += 1;
            }
            Some(Element::Spiral { r, .. }) if r[0].is_finite() && tip.is_some() => {
                let (b, pi, r) = tip.expect("yukarıda bakıldı");
                c.arcs.push(no_arc(b, pi, r, left == Some(true)));
                c.ends.push([flat(b); 2]);
            }
            _ => return Err(Obstacle::SpiralBetween { s: at }),
        }
        let dir = c.arcs[c.arcs.len() - 1].1.dir;
        if left.is_some_and(|l| l != (dir > 0.0)) {
            return Err(Obstacle::SpiralBetween { s: at });
        }
        left = Some(dir > 0.0);
        // aliymandan başlayan klotoid sonraki kurbundur
        let Some(Element::Spiral { b, pi, length, r, left: l, .. }) =
            e.get(i).filter(|e| matches!(e, Element::Spiral { r, .. } if r[0].is_finite()))
        else {
            return Ok((c, i));
        };
        known(&e[i], s)?;
        if *l != (dir > 0.0) {
            return Err(Obstacle::SpiralBetween { s });
        }
        i += 1;
        if r[1].is_infinite() {
            c.exit = Some((*length, flat(*b)));
            return Ok((c, i));
        }
        c.links.push(*length);
        tip = Some((*b, *pi, r[1]));
        s += length;
    }
}

fn parts(a: &Alignment) -> Result<Vec<Part>, Obstacle> {
    let mut out = vec![];
    let mut s = a.start;
    let mut i = 0;
    let e = &a.elements;
    while i < e.len() {
        let from = i;
        match &e[i] {
            Element::Line([p, q]) => out.extend(line(flat(*p), flat(*q))),
            Element::Path(p) => out.extend(p.windows(2).filter_map(|w| line(flat(w[0]), flat(w[1])))),
            // güzergâhta tam daire olmaz: uçları aynı yay yer tutar
            Element::Curve { a, b, .. } if hypot(b[0] - a[0], b[1] - a[1]) < POINT => {}
            _ => {
                let c;
                (c, i) = chain(e, i, s)?;
                c.parts(&mut out);
                i -= 1;
            }
        }
        i += 1;
        s += e[from..i].iter().map(length).sum::<f64>();
    }
    if out.is_empty() {
        return Err(Obstacle::NoPlace);
    }
    Ok(out)
}

impl Chain {
    /// Her ara klotoid, iki yanındaki yayın bir kısmıyla bir some noktası olur; yayların kalanı ayrı some noktalarıdır.
    fn parts(&self, out: &mut Vec<Part>) {
        let last = self.arcs.len() - 1;
        // yayın önceki ve sonraki klotoide verilen kısımları
        let share = |k: usize| {
            let angle = self.arcs[k].1.angle;
            match (k > 0, k < last) {
                (true, true) => [(angle / 2.0).min(SIDE); 2],
                (true, false) => [angle.min(SIDE), 0.0],
                (false, true) => [0.0, angle.min(SIDE)],
                _ => [0.0; 2],
            }
        };
        for (k, (_, arc)) in self.arcs.iter().enumerate() {
            let [before, after] = share(k);
            let free = arc.angle - before - after;
            // bütünü klotoidlere verilen yayda ayrı some noktası yoktur
            let whole = last > 0 && free < 1e-9;
            if !whole {
                let n = (free / WIDEST).ceil().max(1.0);
                for i in 0..n as usize {
                    let at = |i: usize| before + free * i as f64 / n;
                    let entry = self.entry.filter(|_| k == 0 && i == 0);
                    let exit = self.exit.filter(|_| k == last && i + 1 == n as usize);
                    out.extend(self.part([(k, at(i)), (k, at(i + 1))], entry, exit));
                }
            }
            if k < last {
                let next = share(k + 1)[0];
                let entry = self.entry.filter(|_| k == 0 && whole);
                let after_link = self.arcs[k + 1].1.angle - next - share(k + 1)[1];
                let exit = self.exit.filter(|_| k + 1 == last && after_link < 1e-9);
                out.extend(self.part([(k, arc.angle - after), (k + 1, next)], entry, exit));
            }
        }
    }

    /// `k`. dairenin başından `angle` dönülünce varılan yer ve doğrultu.
    fn at(&self, (k, angle): (usize, f64)) -> (P2, P2) {
        let (c, arc) = &self.arcs[k];
        let [a, b] = self.ends[k];
        // uçlarda dosyadaki koordinat
        let p = if angle < 1e-9 {
            a
        } else if arc.angle - angle < 1e-9 {
            b
        } else {
            let v = turn(sub(a, *c), arc.dir * angle);
            [c[0] + v[0], c[1] + v[1]]
        };
        (p, turn(arc.u, arc.dir * angle))
    }

    /// Aynı dairenin iki yeri ya da ardışık iki daire arasındaki some noktası.
    fn part(&self, [from, to]: [(usize, f64); 2], entry: Option<(f64, P2)>, exit: Option<(f64, P2)>) -> Option<Part> {
        let ((p, u), (q, v)) = (self.at(from), self.at(to));
        let (c, arc) = &self.arcs[from.0];
        let end = &self.arcs[to.0].1;
        let [ls, ls2] = [entry, exit].map(|e| e.map_or(0.0, |e| e.0));
        let [before, after] = [ls / (2.0 * arc.r), ls2 / (2.0 * end.r)];
        let u = [turn(u, -arc.dir * before), turn(v, arc.dir * after)];
        let (a, b) = (entry.map_or(p, |e| e.1), exit.map_or(q, |e| e.1));
        let mut pi = Pi { r: Some(arc.r), ls: Some(ls), ls2: (ls != ls2).then_some(ls2), ..Pi::default() };
        let delta;
        if from.0 == to.0 {
            delta = to.1 - from.1 + before + after;
            if delta > 1e-6 {
                [pi.x, pi.y] = corner(*c, arc, u[0], [ls, ls2], delta);
            }
        } else {
            let (lm, la) = (self.links[from.0], (arc.angle - from.1) * arc.r);
            let l = to.1 * end.r;
            delta = la / arc.r + lm / 2.0 * (1.0 / arc.r + 1.0 / end.r) + l / end.r + before + after;
            let shape = compound([arc.r, end.r], [ls, lm, ls2], Some(la), delta).ok()?;
            [pi.x, pi.y] = [a[0] + u[0][0] * shape.t[0], a[1] + u[0][1] * shape.t[0]];
            (pi.r2, pi.lm, pi.la) = (Some(end.r), Some(lm), Some(la));
        }
        Some(Part { a, b, u, bend: (delta > 1e-6).then_some(pi) })
    }
}

/// Tek daireli kurbun some noktası merkezden: gelen ve giden aliymanlar merkeze `R + p`, `R + p2` uzaktadır.
fn corner(c: P2, arc: &Arc, u: P2, ls: [f64; 2], delta: f64) -> P2 {
    let [d, d2] = ls.map(|l| {
        let [_, y] = if l > 0.0 { clothoid(l, arc.r * l) } else { [0.0, 0.0] };
        arc.r + y - arc.r * (1.0 - cos(l / (2.0 * arc.r)))
    });
    // merkezin gelen aliymandaki izinden some noktasına
    let along = (d2 - d * cos(delta)) / sin(delta);
    [c[0] + u[1] * d * arc.dir + u[0] * along, c[1] - u[0] * d * arc.dir + u[1] * along]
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
    let point = |p: P2| Pi { x: p[0], y: p[1], r: Some(0.0), ls: Some(0.0), ls2: None, ..Default::default() };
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
        pis.extend(p.bend);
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

/// Düşey some noktaları. Bakışımsız kurp, tepesinde birleşen iki parabol olduğundan iki some
/// noktasıyla aynen yazılır.
pub(crate) fn vertical(p: &Profile) -> Vec<Pvi> {
    let mut v: Vec<Vertex> = p.vertices.clone();
    v.sort_by(|a, b| a.s.total_cmp(&b.s));
    v.dedup_by(|b, a| b.s - a.s < 1e-3);
    let mut out = vec![];
    let mut add = |s: f64, z: f64, l: f64| out.push(Pvi { s, z, l: Some(l), ..Default::default() });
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

/// Güzergâhın içindeki eşitlikler. Baştan öncekiler yalnız başlangıcı değiştirir: istasyonlara eklenecek kayma onlardandır.
/// Dosyadaki geri istasyon hesaplanana uymuyorsa ya da istasyonlar baştan azalıyorsa hiçbiri alınmaz.
fn equations(a: &Alignment) -> Option<(f64, Vec<Equation>)> {
    let end = a.start + a.elements.iter().map(length).sum::<f64>();
    let mut v = a.equations.clone();
    v.sort_by(|a, b| a.at.total_cmp(&b.at));
    let (mut shift, mut first, mut dir) = (0.0, 0.0, 1.0);
    for e in &v {
        let wrong = e.back.is_some_and(|b| (dir * e.at + shift - b).abs() > JOINED);
        // yolun başından azalan istasyonun karşılığı yoktur
        if wrong || (e.decreasing && e.at <= a.start + POINT) || !e.at.is_finite() || !e.ahead.is_finite() {
            return None;
        }
        dir = if e.decreasing { -1.0 } else { 1.0 };
        shift = e.ahead - dir * e.at;
        if e.at <= a.start + POINT {
            first = shift;
        }
    }
    let all: Vec<_> = v.iter().map(|e| Equation { at: e.at, ahead: e.ahead, decreasing: e.decreasing }).collect();
    Some((first, station::within(&all, a.start, end).iter().map(|e| Equation { at: e.at + first, ..*e }).collect()))
}

/// Dosyadaki deveri, tam olduğu yerdeki daireye koyar; kurbu olmayanların sayısını verir.
fn bank(a: &Alignment, pis: &mut [Pi]) -> usize {
    let Ok(axis) = Axis::new(pis, || 0.0, |_| 0.0) else { return a.banking.len() };
    let mut used = vec![false; a.banking.len()];
    let mut of = |[from, to]: [f64; 2]| {
        let mid = a.start + (from + to) / 2.0;
        // dairenin ortası tam deverin içinde; sonu yazılmamışsa tam dever dairede başlar
        let holds = |b: &crate::Banking| match b.to {
            Some(t) => (b.from - JOINED..=t + JOINED).contains(&mid),
            None => (a.start + from - JOINED..a.start + to).contains(&b.from),
        };
        let i = a.banking.iter().position(holds)?;
        used[i] = true;
        Some(a.banking[i].e)
    };
    for c in &axis.curves {
        pis[c.at].e = of([c.sc, c.m1]);
        if c.compound() {
            pis[c.at].e2 = of([c.m2, c.cs]);
        }
    }
    used.iter().filter(|u| !**u).count()
}

impl LandXml {
    /// Dosyadaki güzergâhlar, dosya sırasıyla.
    pub fn routes(&self) -> Vec<Route> {
        let mut out = vec![];
        for a in &self.alignments {
            let mut axis = convert(a);
            let unplaced = axis.as_mut().map_or(0, |(pis, _)| bank(a, pis));
            let found = equations(a);
            let known_equations = found.is_some();
            let (shift, equations) = found.unwrap_or_default();
            let none = Profile::default();
            let known: Vec<&Profile> = a.profiles.iter().filter(|p| p.vertices.len() > 1).collect();
            for p in if known.is_empty() { vec![&none] } else { known } {
                let mut r = Route {
                    name: a.name.clone(),
                    profile: p.name.clone(),
                    start: a.start + shift,
                    equations: equations.clone(),
                    pis: vec![],
                    pvis: vec![],
                    obstacle: None,
                    remarks: if known_equations { vec![] } else { vec![Remark::Equations] },
                };
                match &axis {
                    Err(e) => r.obstacle = Some(e.clone()),
                    Ok((pis, distance)) => {
                        r.pis = pis.clone();
                        if *distance > SILENT {
                            r.remarks.push(Remark::Deviation { distance: *distance });
                        }
                        if unplaced < a.banking.len() {
                            r.remarks.push(Remark::Superelevation);
                        }
                        if unplaced > 0 {
                            r.remarks.push(Remark::SuperelevationUnplaced { count: unplaced });
                        }
                        if p.vertices.is_empty() {
                            r.remarks.push(Remark::NoProfile);
                        } else {
                            // düşey some noktaları da eşitliksiz istasyondadır (şema, "station")
                            r.pvis = vertical(p);
                            r.pvis.iter_mut().for_each(|p| p.s += shift);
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
