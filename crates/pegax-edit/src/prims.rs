//! Nesnenin kesin geometrisi (f64, dünya koordinatı): seçme ve yakalama ekran verisinden değil bundan yapılır.

use pegax_geom::arc::bulge_arc;
use pegax_geom::math::{atan, atan2, cos, hypot, sin, to_degrees, to_radians};
use pegax_geom::Affine;
use pegax_model::{Document, EntRef, EntityTable, Kind};
use std::f64::consts::{PI, TAU};

pub type P3 = [f64; 3];
pub type P2 = [f64; 2];

/// Kutu: x0, y0, x1, y1; boşken ters.
pub type Box4 = [f64; 4];
pub const EMPTY: Box4 = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arc {
    pub c: P2,
    pub r: f64,
    /// başlangıç doğrultusu ve işaretli açıklık, radyan
    pub start: f64,
    pub sweep: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum El {
    Seg(P2, P2),
    Arc(Arc),
}

impl Arc {
    pub fn at(&self, t: f64) -> P2 {
        let a = self.start + self.sweep * t;
        [self.c[0] + self.r * cos(a), self.c[1] + self.r * sin(a)]
    }
    pub fn full(&self) -> bool {
        self.sweep.abs() >= TAU - 1e-9
    }
    /// Doğrultunun yay üzerindeki yeri; yay dışındaysa 1'den büyük.
    pub fn param(&self, angle: f64) -> f64 {
        let d = if self.sweep < 0.0 { self.start - angle } else { angle - self.start };
        d.rem_euclid(TAU) / self.sweep.abs()
    }
    pub fn param_of(&self, p: P2) -> f64 {
        self.param(atan2(p[1] - self.c[1], p[0] - self.c[0]))
    }
    /// İki uç ve kabarıklıktan.
    pub fn bulge(a: P2, b: P2, k: f64) -> Arc {
        let h = (1.0 - k * k) / (4.0 * k);
        let c = [(a[0] + b[0]) / 2.0 - (b[1] - a[1]) * h, (a[1] + b[1]) / 2.0 + (b[0] - a[0]) * h];
        Arc { c, r: hypot(a[0] - c[0], a[1] - c[1]), start: atan2(a[1] - c[1], a[0] - c[0]), sweep: 4.0 * atan(k) }
    }
}

pub fn dist(a: P2, b: P2) -> f64 {
    hypot(a[0] - b[0], a[1] - b[1])
}
pub fn lerp(a: P2, b: P2, t: f64) -> P2 {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

impl El {
    pub fn at(&self, t: f64) -> P2 {
        match self {
            El::Seg(a, b) => match t {
                0.0 => *a,
                1.0 => *b,
                t => lerp(*a, *b, t),
            },
            El::Arc(a) => a.at(t),
        }
    }
    pub fn length(&self) -> f64 {
        match self {
            El::Seg(a, b) => dist(*a, *b),
            El::Arc(a) => a.r * a.sweep.abs(),
        }
    }
    /// En yakın noktanın yeri, 0–1.
    pub fn nearest(&self, p: P2) -> f64 {
        match self {
            El::Seg(a, b) => {
                let d = [b[0] - a[0], b[1] - a[1]];
                let l = d[0] * d[0] + d[1] * d[1];
                if l == 0.0 {
                    return 0.0;
                }
                (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0)
            }
            El::Arc(a) => {
                let t = a.param_of(p);
                if t <= 1.0 {
                    t
                } else if dist(p, a.at(0.0)) <= dist(p, a.at(1.0)) {
                    0.0
                } else {
                    1.0
                }
            }
        }
    }
    pub fn part(&self, t0: f64, t1: f64) -> El {
        match self {
            El::Seg(..) => El::Seg(self.at(t0), self.at(t1)),
            El::Arc(a) => El::Arc(Arc { start: a.start + a.sweep * t0, sweep: a.sweep * (t1 - t0), ..*a }),
        }
    }
    pub fn grow(&self, b: &mut Box4) {
        put(b, self.at(0.0));
        put(b, self.at(1.0));
        if let El::Arc(a) = self {
            for q in 0..4 {
                if a.param(q as f64 * PI / 2.0) <= 1.0 {
                    let (dx, dy) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][q];
                    put(b, [a.c[0] + a.r * dx, a.c[1] + a.r * dy]);
                }
            }
        }
    }
    /// Taşıyan doğru ya da çemberlerin kesişimleri: (bu elemandaki yer, ötekindeki yer). Yerler 0–1 dışında da olabilir;
    /// yayda dışarısı 1'den büyüktür.
    pub fn meets(&self, o: &El) -> Vec<(f64, f64)> {
        match (self, o) {
            (El::Seg(a, b), El::Seg(c, d)) => {
                let (u, v) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
                let det = u[0] * v[1] - u[1] * v[0];
                // koşutlukta bağıl eşik
                if det.abs() <= 1e-12 * hypot(u[0], u[1]) * hypot(v[0], v[1]) {
                    return vec![];
                }
                let w = [c[0] - a[0], c[1] - a[1]];
                vec![((w[0] * v[1] - w[1] * v[0]) / det, (w[0] * u[1] - w[1] * u[0]) / det)]
            }
            (El::Seg(a, b), El::Arc(k)) => {
                let l = dist(*a, *b);
                if l == 0.0 {
                    return vec![];
                }
                let u = [(b[0] - a[0]) / l, (b[1] - a[1]) / l];
                let w = [k.c[0] - a[0], k.c[1] - a[1]];
                let along = w[0] * u[0] + w[1] * u[1];
                let off = w[0] * u[1] - w[1] * u[0];
                chord(k.r, off).into_iter().map(|h| (along + h) / l).map(|t| (t, k.param_of(lerp(*a, *b, t)))).collect()
            }
            (El::Arc(_), El::Seg(..)) => o.meets(self).into_iter().map(|(a, b)| (b, a)).collect(),
            (El::Arc(p), El::Arc(q)) => {
                let d = dist(p.c, q.c);
                if d < 1e-12 * p.r.max(q.r) {
                    return vec![];
                }
                let x = (d * d + p.r * p.r - q.r * q.r) / (2.0 * d);
                let u = [(q.c[0] - p.c[0]) / d, (q.c[1] - p.c[1]) / d];
                let m = [p.c[0] + u[0] * x, p.c[1] + u[1] * x];
                chord(p.r, x).into_iter().map(|h| [m[0] - u[1] * h, m[1] + u[0] * h]).map(|i| (p.param_of(i), q.param_of(i))).collect()
            }
        }
    }
}

/// Merkezden `d` uzaktaki kirişin yarı boyları; teğette tek.
fn chord(r: f64, d: f64) -> Vec<f64> {
    let k = (r - d.abs()) * (r + d.abs());
    if k < -1e-9 * r * r {
        vec![]
    } else if k <= 1e-14 * r * r {
        vec![0.0]
    } else {
        vec![-k.sqrt(), k.sqrt()]
    }
}

pub fn put(b: &mut Box4, p: P2) {
    if p[0].is_finite() && p[1].is_finite() {
        *b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    }
}

/// Nesnenin yakalanabilir parçası.
#[derive(Clone, Debug)]
pub enum Prim {
    /// `ends`: iki ucu gerçek köşe mi; `z`: iki ucun kotu
    Curve { el: El, ends: [bool; 2], z: [f64; 2] },
    /// nokta nesnesi, yazı ya da blok yerleştirme yeri
    Node { p: P3, insert: bool },
    /// içine tıklanınca seçilen alan (dolu tarama, yazı kutusu)
    Area(Vec<P2>),
}

impl Prim {
    /// Açıları koruyan dönüşümden sonraki hali.
    pub fn moved(&self, t: &Affine) -> Prim {
        let q = |p: P2| [t.x(p[0], p[1]), t.y(p[0], p[1])];
        match self {
            Prim::Curve { el: El::Seg(a, b), ends, z } => Prim::Curve { el: El::Seg(q(*a), q(*b)), ends: *ends, z: *z },
            Prim::Curve { el: El::Arc(a), ends, z } => {
                let a = Arc { c: q(a.c), start: a.start + to_radians(t.rot_deg()), ..*a };
                Prim::Curve { el: El::Arc(a), ends: *ends, z: *z }
            }
            Prim::Node { p, insert } => {
                let [x, y] = q([p[0], p[1]]);
                Prim::Node { p: [x, y, p[2]], insert: *insert }
            }
            Prim::Area(a) => Prim::Area(a.iter().map(|p| q(*p)).collect()),
        }
    }
}

/// Bu kadar parçadan sonrası alınmaz: iç içe büyük bloklar.
const LIMIT: usize = 200_000;

pub fn of(doc: &Document, i: usize) -> Vec<Prim> {
    let mut out = vec![];
    entity(doc, &doc.entities, i, &Affine::IDENTITY, 0, &mut out);
    out
}

/// Açıyı koruyan dönüşüm mü (daire daire kalır)?
pub fn similar(t: &Affine) -> bool {
    let k = t.a.abs().max(t.b.abs()).max(1e-300) * 1e-9;
    (t.a - t.d).abs() <= k && (t.b + t.c).abs() <= k || (t.a + t.d).abs() <= k && (t.b - t.c).abs() <= k
}

fn arc(out: &mut Vec<Prim>, a: Arc, z: f64, ends: bool, t: &Affine) {
    if similar(t) {
        let mirror = t.a * t.d - t.b * t.c < 0.0;
        let p = a.at(0.0);
        let (c, s) = ([t.x(a.c[0], a.c[1]), t.y(a.c[0], a.c[1])], [t.x(p[0], p[1]), t.y(p[0], p[1])]);
        let el =
            El::Arc(Arc { c, r: a.r * t.scale(), start: atan2(s[1] - c[1], s[0] - c[0]), sweep: if mirror { -a.sweep } else { a.sweep } });
        return out.push(Prim::Curve { el, ends: [ends; 2], z: [z; 2] });
    }
    let n = ((a.sweep.abs() / TAU * 72.0).ceil() as usize).max(4);
    let p: Vec<P2> = (0..=n).map(|i| a.at(i as f64 / n as f64)).collect();
    chain(out, &p, false, |_| z, |i| ends && (i == 0 || i == n), t);
}

fn chain(out: &mut Vec<Prim>, p: &[P2], closed: bool, z: impl Fn(usize) -> f64, real: impl Fn(usize) -> bool, t: &Affine) {
    let w = |i: usize| [t.x(p[i][0], p[i][1]), t.y(p[i][0], p[i][1])];
    for i in 0..if closed && p.len() > 2 { p.len() } else { p.len().saturating_sub(1) } {
        let j = (i + 1) % p.len();
        out.push(Prim::Curve { el: El::Seg(w(i), w(j)), ends: [real(i), real(j)], z: [z(i), z(j)] });
    }
}

/// Kabarıklıklı köşeler: x, y, kot, kabarıklık.
fn bulged(out: &mut Vec<Prim>, v: &[[f64; 4]], closed: bool, t: &Affine) {
    for i in 0..if closed && v.len() > 1 { v.len() } else { v.len().saturating_sub(1) } {
        let (a, b) = (v[i], v[(i + 1) % v.len()]);
        let (p, q) = ([a[0], a[1]], [b[0], b[1]]);
        if a[3].abs() > 1e-9 && dist(p, q) > 0.0 {
            if similar(t) {
                arc(out, Arc::bulge(p, q, a[3]), a[2], true, t);
            } else {
                let mut m = vec![a[0], a[1]];
                bulge_arc(a[0], a[1], b[0], b[1], a[3], &mut m);
                m.extend(q);
                let m: Vec<P2> = m.as_chunks::<2>().0.iter().map(|c| [c[0], c[1]]).collect();
                chain(out, &m, false, |_| a[2], |i| i == 0 || i + 1 == m.len(), t);
            }
        } else {
            chain(out, &[p, q], false, |i| [a[2], b[2]][i], |_| true, t);
        }
    }
}

fn pairs(f: &[f64]) -> Vec<P2> {
    f.as_chunks::<2>().0.iter().map(|p| [p[0], p[1]]).collect()
}

/// Yazının yaklaşık kutusu (kesin eni yazı tipini bilen arayüz hesaplar).
fn text_box(e: &EntRef, f: &[f64], i: &[i32], raw: &str) -> Vec<P2> {
    let h = f[3];
    let (lines, plain);
    let (w, tall, ha, va);
    let mut at = [f[0], f[1]];
    let mut rot = f[4];
    if e.kind() == Kind::MText {
        plain = pegax_model::mtext::parse(raw).text;
        lines = plain.lines().count().max(1) as f64;
        let longest = plain.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64 * h * 0.75;
        w = if f[5] > 0.0 { longest.min(f[5]) } else { longest };
        tall = h * (1.0 + (lines - 1.0) * 5.0 / 3.0);
        if i[1] != 0 {
            rot = to_degrees(atan2(f[8], f[7]));
        }
        let k = i[0].clamp(1, 9) - 1;
        (ha, va) = (k % 3, 3 - k / 3);
    } else {
        w = raw.chars().count() as f64 * h * 0.75 * if (0.05..20.0).contains(&f[5]) { f[5] } else { 1.0 };
        tall = h;
        (ha, va) = (i[0], i[1]);
        if (ha != 0 || va != 0) && i[2] != 0 && !matches!(ha, 3 | 5) {
            at = [f[7], f[8]];
        }
    }
    let x = [0.0, -w / 2.0, -w, 0.0, -w / 2.0, 0.0][ha.clamp(0, 5) as usize];
    let y = if ha == 4 { -tall / 2.0 } else { [0.0, 0.0, -tall / 2.0, -tall][va.clamp(0, 3) as usize] };
    let t = Affine::translate(at[0], at[1]).then(&Affine::rotate(rot));
    [[x, y], [x + w, y], [x + w, y + tall], [x, y + tall]].iter().map(|p| [t.x(p[0], p[1]), t.y(p[0], p[1])]).collect()
}

/// Taşımada, çizimde ve seçmede aynı yer: 210 normali.
pub(crate) fn frame(e: &EntRef, t: &Affine) -> Affine {
    let Some((n, z)) = e.normal() else { return *t };
    match e.kind() {
        Kind::Line | Kind::Ray | Kind::Point | Kind::Face3d | Kind::Text | Kind::Attrib | Kind::Attdef | Kind::MText => *t,
        Kind::Polyline if e.ints()[0] & (8 | 16 | 64) != 0 => *t,
        _ if n[0].abs() > 1e-9 || n[1].abs() > 1e-9 => t.then(&Affine::ocs(n, z)),
        _ if n[2] < 0.0 => t.then(&Affine::scaling(-1.0, 1.0)),
        _ => *t,
    }
}

fn entity(doc: &Document, table: &EntityTable, k: usize, t: &Affine, depth: u32, out: &mut Vec<Prim>) {
    let e = table.get(k);
    // silinmişin kutusu da bilinir: geri alınabilir
    if out.len() > LIMIT || e.is_paper() || (e.is_hidden() && !e.is_deleted()) || e.color() < 0 {
        return;
    }
    let (f, i) = (e.f(), e.ints());
    let t = &frame(&e, t);
    let node = |out: &mut Vec<Prim>, x: f64, y: f64, z: f64, insert| out.push(Prim::Node { p: [t.x(x, y), t.y(x, y), z], insert });
    match e.kind() {
        Kind::Line => {
            chain(out, &[[f[0], f[1]], [f[3], f[4]]], false, |i| f[3 * i + 2], |_| true, t);
        }
        Kind::LwPolyline => {
            let v: Vec<_> = f[1..].as_chunks::<3>().0.iter().map(|v| [v[0], v[1], e.elevation().unwrap_or(f[0]), v[2]]).collect();
            bulged(out, &v, i[0] & 1 != 0, t);
        }
        Kind::Polyline if i[0] & (16 | 64) != 0 => {
            // ağ: köşeler ve yüz kenarları ekrandakiyle aynı yerde; yakalamaya köşeler yeter
            let v: Vec<_> =
                f.as_chunks::<4>().0.iter().zip(&i[3..]).filter(|(_, b)| i[0] & 64 == 0 || *b & 64 != 0).map(|(v, _)| v).collect();
            v.windows(2).for_each(|w| chain(out, &[[w[0][0], w[0][1]], [w[1][0], w[1][1]]], false, |i| w[i][2], |_| true, t));
        }
        Kind::Polyline => {
            let v: Vec<_> =
                f.as_chunks::<4>().0.iter().zip(&i[3..]).filter(|(_, b)| **b & 16 == 0).map(|(v, _)| [v[0], v[1], v[2], v[3]]).collect();
            bulged(out, &v, i[0] & 1 != 0, t);
        }
        Kind::Circle => arc(out, Arc { c: [f[0], f[1]], r: f[3], start: 0.0, sweep: TAU }, f[2], false, t),
        Kind::Arc => {
            let sweep = (f[5] - f[4]).rem_euclid(360.0);
            let sweep = if sweep == 0.0 { 360.0 } else { sweep };
            arc(out, Arc { c: [f[0], f[1]], r: f[3], start: to_radians(f[4]), sweep: to_radians(sweep) }, f[2], true, t);
        }
        Kind::Point => node(out, f[0], f[1], if f[2].is_nan() { 0.0 } else { f[2] }, false),
        Kind::Face3d => {
            let p: Vec<P2> = f.as_chunks::<3>().0.iter().map(|p| [p[0], p[1]]).collect();
            let n = if dist(p[2], p[3]) < 1e-9 { 3 } else { 4 };
            chain(out, &p[..n], true, |i| f[3 * i + 2], |_| true, t);
        }
        Kind::Solid | Kind::Trace => {
            let p = [0, 1, 3, 2].map(|i| [f[3 * i], f[3 * i + 1]]);
            chain(out, &p, true, |_| 0.0, |_| true, t);
            out.push(Prim::Area(p.iter().map(|p| [t.x(p[0], p[1]), t.y(p[0], p[1])]).collect()));
        }
        // blok içindeki tanım ve görünmez öznitelik çizilmez
        Kind::Attdef => {}
        Kind::Text | Kind::Attrib if i.get(5).is_some_and(|v| v & pegax_model::document::ATTRIB_HIDDEN != 0) => {}
        Kind::Text | Kind::Attrib | Kind::MText => {
            let b = text_box(&e, f, i, e.str(0).unwrap_or(""));
            out.push(Prim::Area(b.iter().map(|p| [t.x(p[0], p[1]), t.y(p[0], p[1])]).collect()));
            node(out, f[0], f[1], f[2], true);
        }
        Kind::Insert => {
            node(out, f[0], f[1], f[2], true);
            let Some(b) = e.str(0).and_then(|n| doc.block(n)).filter(|_| depth <= 10) else { return };
            for c in 0..i[0].clamp(1, 50) {
                for r in 0..i[1].clamp(1, 50) {
                    let m = Affine::translate(f[0], f[1])
                        .then(&Affine::rotate(f[6]))
                        .then(&Affine::translate(c as f64 * f[7], r as f64 * f[8]));
                    let m = m.then(&Affine::scaling(f[3], f[4])).then(&Affine::translate(-b.base[0], -b.base[1]));
                    let m = t.then(&m);
                    b.entities.clone().for_each(|q| entity(doc, &doc.block_entities, q as usize, &m, depth + 1, out));
                }
            }
        }
        Kind::Dimension => {
            let Some(b) = e.str(0).and_then(|n| doc.block(n)).filter(|_| depth <= 10) else { return };
            b.entities.clone().for_each(|q| entity(doc, &doc.block_entities, q as usize, t, depth + 1, out));
        }
        Kind::Ellipse => {
            let (t0, mut t1) = (f[7], f[8]);
            if t1 <= t0 {
                t1 += TAU;
            }
            let full = (t1 - t0 - TAU).abs() < 1e-9;
            let n = (((t1 - t0) / TAU * 72.0).ceil() as usize).max(8);
            let at = |k: usize| {
                let a = t0 + (t1 - t0) * k as f64 / n as f64;
                [f[0] + f[3] * cos(a) - f[6] * f[4] * sin(a), f[1] + f[4] * cos(a) + f[6] * f[3] * sin(a)]
            };
            let p: Vec<P2> = (0..=n).map(at).collect();
            chain(out, &p, false, |_| f[2], |i| !full && (i == 0 || i == n), t);
        }
        Kind::Ray => {
            let far = pegax_model::tessellate::RAY;
            let end = |k: f64| [f[0] + f[3] * k, f[1] + f[4] * k];
            chain(out, &[end(if i[0] != 0 { -far } else { 0.0 }), end(far)], false, |_| f[2], |k| k == 0 && i[0] == 0, t);
            node(out, f[0], f[1], f[2], false);
        }
        Kind::Spline if i[4] > 0 && e.curve().is_some() => {
            let p = e.curve().map_or(vec![], |c| c.flatten(0.02));
            let q: Vec<P2> = p.iter().map(|p| [p.1[0], p.1[1]]).collect();
            chain(out, &q, false, |k| p[k].1[2], |k| i[0] & 1 == 0 && (k == 0 || k + 1 == p.len()), t);
        }
        Kind::Spline => {
            let (c, rest) = f.split_at(i[1] as usize);
            let fit = &rest[..i[2] as usize];
            let p = pairs(if fit.len() >= 4 { fit } else { c });
            chain(out, &p, i[0] & 1 != 0, |_| 0.0, |i| i == 0 || i + 1 == p.len(), t);
        }
        Kind::Leader => chain(out, &pairs(f), false, |_| 0.0, |_| true, t),
        Kind::Ole2Frame => chain(out, &[[f[0], f[1]], [f[2], f[1]], [f[2], f[3]], [f[0], f[3]]], true, |_| 0.0, |_| true, t),
        Kind::Hatch => {
            let Some(h) = e.hatch() else { return };
            for l in &h.loops {
                let p = pairs(l);
                chain(out, &p, true, |_| f[0], |_| false, t);
                if h.solid {
                    out.push(Prim::Area(p.iter().map(|p| [t.x(p[0], p[1]), t.y(p[0], p[1])]).collect()));
                }
            }
        }
        Kind::Other => {}
    }
}

pub fn bounds(p: &[Prim]) -> Box4 {
    let mut b = EMPTY;
    for p in p {
        match p {
            Prim::Curve { el, .. } => el.grow(&mut b),
            Prim::Node { p, .. } => put(&mut b, [p[0], p[1]]),
            Prim::Area(a) => a.iter().for_each(|p| put(&mut b, *p)),
        }
    }
    b
}

/// Çift–tek kuralı.
pub fn inside(a: &[P2], p: P2) -> bool {
    let mut c = false;
    for i in 0..a.len() {
        let (q, r) = (a[i], a[(i + 1) % a.len()]);
        if (q[1] > p[1]) != (r[1] > p[1]) && p[0] < (r[0] - q[0]) * (p[1] - q[1]) / (r[1] - q[1]) + q[0] {
            c = !c;
        }
    }
    c
}
