//! Dosyanın çizime çevrilmesi: üçgenler yüzeyin, güzergâhlar kendi adındaki katmana.

use crate::route::{length, vertical, Arc};
use crate::{Alignment, Element, LandXml, Network, Pipe, ShapeKind, Size, Structure, P3};
use pegax_calc::profile::Profile;
use pegax_geom::arc::bulge_arc;
use pegax_geom::math::{atan2, cos, hypot, sin, tan, to_degrees};
use pegax_model::document::{Common, Kind, NameId, Note};
use pegax_model::export::sym_name;
use pegax_model::Document;
use std::collections::{HashMap, HashSet};
use std::f64::consts::PI;

const SURFACES: [u32; 4] = [0xFF00_8080, 0xFF80_4000, 0xFF00_80FF, 0xFF80_8000];
const ROUTES: [u32; 4] = [0xFFFF_0000, 0xFFFF_00FF, 0xFFFF_8000, 0xFF80_80FF];
const TEXT: f64 = 1.0;
/// Klotoidin kirişten sapması.
const TOLERANCE: f64 = 0.005;

fn text(doc: &mut Document, layer: NameId, p: P3, s: &str) {
    turned(doc, layer, p, 0.0, s);
}
/// `angle` derece.
fn turned(doc: &mut Document, layer: NameId, p: P3, angle: f64, s: &str) {
    let e = &mut doc.entities;
    e.push_fs(&[p[0], p[1], if p[2].is_nan() { 0.0 } else { p[2] }, TEXT, angle, 1.0, 0.0, 0.0, 0.0]);
    [0, 0, 0, NameId::NONE.0 as i32, 0].into_iter().for_each(|i| e.push_i(i));
    e.push_str(Some(&[s]));
    e.finish(Kind::Text, &Common::on(layer), e.len() as u32);
}

/// Geçiş eğrisi: eğriliği baştan sona doğrusal değişir.
struct Transition {
    a: P3,
    b: P3,
    length: f64,
    /// işaretli eğrilik (sola artı) ve baştaki doğrultu
    k: [f64; 2],
    start: f64,
}
impl Transition {
    fn new(a: P3, b: P3, pi: P3, length: f64, r: [f64; 2], left: bool) -> Transition {
        let dir = if left { 1.0 } else { -1.0 };
        Transition { a, b, length, k: r.map(|r| dir / r), start: atan2(pi[1] - a[1], pi[0] - a[0]) }
    }
    fn angle(&self, s: f64) -> f64 {
        self.start + self.k[0] * s + (self.k[1] - self.k[0]) * s * s / (2.0 * self.length)
    }
    /// 0'dan `end`'e `n` eşit adımdaki yerler; kapanma farkı katılmamış.
    fn walk(&self, end: f64, n: usize) -> Vec<[f64; 2]> {
        // üç noktalı Gauss
        const G: [(f64, f64); 3] = [(-0.774_596_669_241_483_4, 5.0 / 18.0), (0.0, 8.0 / 18.0), (0.774_596_669_241_483_4, 5.0 / 18.0)];
        let h = end / n as f64;
        let mut p = vec![[self.a[0], self.a[1]]];
        for i in 0..n {
            let mut q = p[i];
            for (x, w) in G {
                let t = self.angle((i as f64 + 0.5 + x / 2.0) * h);
                q = [q[0] + w * h * cos(t), q[1] + w * h * sin(t)];
            }
            p.push(q);
        }
        p
    }
    fn steps(&self) -> usize {
        let sharpest = self.k[0].abs().max(self.k[1].abs()).max(1e-12);
        (self.length / (8.0 * TOLERANCE / sharpest).sqrt()).ceil().clamp(2.0, 2000.0) as usize
    }
    /// Uçtaki küçük kapanma farkı; boyunca doğrusal dağıtılır.
    fn miss(&self) -> [f64; 2] {
        let n = self.steps();
        let end = self.walk(self.length, n)[n];
        [self.b[0] - end[0], self.b[1] - end[1]]
    }
    fn points(&self) -> Vec<P3> {
        let n = self.steps();
        let p = self.walk(self.length, n);
        let miss = [self.b[0] - p[n][0], self.b[1] - p[n][1]];
        let at = |i: usize| i as f64 / n as f64;
        let z = |i: usize| self.a[2] + (self.b[2] - self.a[2]) * at(i);
        p.iter().enumerate().map(|(i, p)| [p[0] + miss[0] * at(i), p[1] + miss[1] * at(i), z(i)]).collect()
    }
    /// `s` uzaklığındaki yer ve doğrultu.
    fn at(&self, s: f64) -> ([f64; 2], [f64; 2]) {
        let (n, miss, t) = (self.steps(), self.miss(), self.angle(s));
        let p = self.walk(s, n)[n];
        let f = s / self.length;
        ([p[0] + miss[0] * f, p[1] + miss[1] * f], [cos(t), sin(t)])
    }
}

/// Köşeler ve her köşeden sonraki yayın kabarıklığı; birleşen elemanlar tek çizgidir.
fn chains(elements: &[Element]) -> Vec<Vec<(P3, f64)>> {
    let mut out: Vec<Vec<(P3, f64)>> = vec![];
    for e in elements {
        let v: Vec<(P3, f64)> = match e {
            Element::Line(p) => p.iter().map(|p| (*p, 0.0)).collect(),
            Element::Path(p) => p.iter().map(|p| (*p, 0.0)).collect(),
            Element::Curve { a, b, c, left, .. } => {
                let arc = Arc::new(*a, *b, *c, *left);
                // tam daireye yakın yay iki parça
                let n = if arc.angle > PI * 1.5 { 2 } else { 1 };
                let bulge = arc.dir * tan(arc.angle / (4 * n) as f64);
                let mut v = vec![(*a, bulge)];
                if n == 2 {
                    let (s, k) = (sin(arc.dir * arc.angle / 2.0), cos(arc.angle / 2.0));
                    let d = [a[0] - c[0], a[1] - c[1]];
                    v.push(([c[0] + d[0] * k - d[1] * s, c[1] + d[0] * s + d[1] * k, (a[2] + b[2]) / 2.0], bulge));
                }
                v.push((*b, 0.0));
                v
            }
            Element::Spiral { a, b, pi, length, r, left, .. } => {
                Transition::new(*a, *b, *pi, *length, *r, *left).points().into_iter().map(|p| (p, 0.0)).collect()
            }
        };
        match out.last_mut() {
            Some(l) if hypot(l[l.len() - 1].0[0] - v[0].0[0], l[l.len() - 1].0[1] - v[0].0[1]) < 1e-3 => {
                l.pop();
                l.extend(v);
            }
            _ => out.push(v),
        }
    }
    out
}

/// Güzergâhın `s` istasyonundaki yeri ve ilerleme doğrultusu; yolun kurulup kurulamadığına bağlı değildir.
fn locate(a: &Alignment, s: f64) -> Option<([f64; 2], [f64; 2])> {
    let mut at = s - a.start;
    let last = a.elements.len().checked_sub(1)?;
    // yuvarlanmış istasyon uçtan az taşabilir
    if at < -SLACK {
        return None;
    }
    at = at.max(0.0);
    for (i, e) in a.elements.iter().enumerate() {
        let l = length(e);
        if at > l && (i < last || at > l + SLACK) {
            at -= l;
            continue;
        }
        let at = at.min(l);
        let on = |p: P3, q: P3, d: f64| {
            let l = hypot(q[0] - p[0], q[1] - p[1]);
            let u = [(q[0] - p[0]) / l, (q[1] - p[1]) / l];
            (l > 0.0).then_some(([p[0] + u[0] * d, p[1] + u[1] * d], u))
        };
        // kırık çizgide `at`'in düştüğü parça
        let along = |p: &[P3]| {
            let mut at = at;
            for (i, w) in p.windows(2).enumerate() {
                let l = hypot(w[1][0] - w[0][0], w[1][1] - w[0][1]);
                if l > 0.0 && (at <= l || i + 2 == p.len()) {
                    return on(w[0], w[1], at.min(l));
                }
                at -= l;
            }
            None
        };
        return match e {
            Element::Line([p, q]) => on(*p, *q, at),
            Element::Path(p) => along(p),
            Element::Curve { a: p, b, c, left, .. } => {
                let arc = Arc::new(*p, *b, *c, *left);
                let t = arc.dir * if l > 0.0 { arc.angle * at / l } else { 0.0 };
                let turn = |v: [f64; 2]| [v[0] * cos(t) - v[1] * sin(t), v[0] * sin(t) + v[1] * cos(t)];
                let d = turn([p[0] - c[0], p[1] - c[1]]);
                Some(([c[0] + d[0], c[1] + d[1]], turn(arc.u)))
            }
            Element::Spiral { a: p, b, pi, length, r, left, .. } if *length > 0.0 => {
                Some(Transition::new(*p, *b, *pi, *length, *r, *left).at(at))
            }
            Element::Spiral { a: p, b, .. } => on(*p, *b, 0.0),
        };
    }
    None
}
const SLACK: f64 = 0.01;

/// En kesitler, eksene dik düşey düzlemde 3B çizgiler. Yeri bulunamayanların sayısını verir.
fn sections(doc: &mut Document, a: &Alignment, name: &str) -> usize {
    // birden çok profil varsa zemininki çok noktalı ve düşey kurpsuzdur
    let rank = |p: &&crate::Profile| (p.vertices.iter().all(|v| v.l == [0.0; 2] && v.r.is_none()), p.vertices.len());
    let line = a.profiles.iter().filter(|p| p.vertices.len() > 1).min_by_key(rank);
    let grade = line.and_then(|p| Profile::new(&vertical(p), |_, _| 0.0).ok());
    // kot ya olduğu gibi ya da kırmızı çizgiden ölçülmüş yazılır, Civil 3D'de zemin öyle, tasarım böyledir: hangisinde kesitler
    // kırmızı çizgiye yakınsa odur
    let relative = [false, true].map(|design| {
        grade.as_ref().is_some_and(|g| {
            let (mut near, mut far) = (0.0, 0.0);
            for q in a.sections.iter().filter(|q| q.design == design) {
                let z = g.z(q.s);
                for p in q.lines.iter().flatten() {
                    near += p[1].abs();
                    far += (p[1] - z).abs();
                }
            }
            near < far
        })
    });
    let mut layers = [None; 2];
    let mut lost = 0;
    for q in &a.sections {
        let Some((p, u)) = locate(a, q.s) else {
            lost += 1;
            continue;
        };
        let z = grade.as_ref().filter(|_| relative[q.design as usize]).map_or(0.0, |g| g.z(q.s));
        for l in q.lines.iter().filter(|l| l.len() > 1) {
            let layer = *layers[q.design as usize].get_or_insert_with(|| match q.design {
                true => doc.add_layer(&format!("{name}_KESIT_TASARIM"), 0xFF00_FF80),
                false => doc.add_layer(&format!("{name}_KESIT"), 0xFF80_8080),
            });
            let v: Vec<P3> = l.iter().map(|[d, h]| [p[0] + u[1] * d, p[1] - u[0] * d, h + z]).collect();
            doc.push_polyline3(layer, &v);
        }
    }
    lost
}

/// Borunun çizgisi: ucundaki bacalar arasında, bacadaki akar kotlarıyla.
fn pipe(of: &HashMap<&str, &Structure>, p: &Pipe) -> Option<[P3; 2]> {
    let [a, b] = [0, 1].map(|i| {
        let s = of.get(&p.ends[i][..])?;
        let z = s.inverts.iter().find(|v| v.0 == p.name).map_or(f64::NAN, |v| v.1);
        s.p.map(|q| [q[0], q[1], z])
    });
    Some([a?, b?])
}

/// Bacalar kapak kotunda nokta, borular akar kotunda çizgi; borunun üstünde ölçüsü ve eğimi. Yeri olmayanların sayısını verir.
fn network(doc: &mut Document, n: &Network, name: &str) -> usize {
    let mut lost = n.structures.iter().filter(|s| s.p.is_none()).count();
    if n.structures.iter().any(|s| s.p.is_some()) {
        let [layer, names] = [doc.add_layer(&format!("{name}_BACA"), 0xFFFF_FFFF), doc.add_layer(&format!("{name}_BACA_ADI"), 0xFFFF_FF00)];
        for (s, p) in n.structures.iter().filter_map(|s| Some((s, s.p?))) {
            doc.push_point(layer, p, &s.name, "");
            text(doc, names, p, &s.name);
        }
    }
    let of: HashMap<&str, &Structure> = n.structures.iter().map(|s| (&s.name[..], s)).collect();
    for p in &n.pipes {
        let Some([a, b]) = pipe(&of, p) else {
            lost += 1;
            continue;
        };
        let layer = doc.add_layer(&format!("{name}_BORU"), 0xFF00_80FF);
        // ara noktadan geçen yay: çevre açı π − θ/2
        let bulge = p.through.map_or(0.0, |m| {
            let ([ux, uy], [vx, vy]) = ([a[0] - m[0], a[1] - m[1]], [b[0] - m[0], b[1] - m[1]]);
            let inscribed = atan2(ux * vy - uy * vx, ux * vx + uy * vy);
            let half = PI - inscribed.abs();
            // ara nokta kirişin solundaysa yay sağa döner
            tan(half / 2.0) * if inscribed > 0.0 { -1.0 } else { 1.0 }
        });
        let bulge = if bulge.is_finite() && bulge.abs() > 1e-9 { bulge } else { 0.0 };
        polyline(doc, layer, &[(a, bulge), (b, 0.0)]);
        let chord = hypot(b[0] - a[0], b[1] - a[1]);
        let long = if bulge == 0.0 {
            chord
        } else {
            chord * (1.0 + bulge * bulge) / (2.0 * bulge.abs()) * 2.0 * pegax_geom::math::atan(bulge.abs())
        };
        let mm = |v: f64| format!("{:.0}", v * 1000.0);
        let size = match p.size {
            Size::Circle(d) => format!("Ø{}", mm(d)),
            Size::Box(w, h) => format!("{}×{}", mm(w), mm(h)),
            // birimi yazılmamış sayı çevrilmez
            Size::Raw(d) => format!("Ø{d}?"),
            Size::Unknown => p.name.clone(),
        };
        let slope = (a[2] - b[2]).abs() / long * 100.0;
        let label = if slope.is_finite() { format!("{size} L={long:.2} %{slope:.2}") } else { format!("{size} L={long:.2}") };
        // soldan sağa okunur; yayda tepesinde
        let flip = b[0] < a[0];
        let angle = to_degrees(if flip { atan2(a[1] - b[1], a[0] - b[0]) } else { atan2(b[1] - a[1], b[0] - a[0]) });
        let top = [b[1] - a[1], a[0] - b[0]].map(|v| v * bulge / 2.0);
        let mid = [(a[0] + b[0]) / 2.0 + top[0], (a[1] + b[1]) / 2.0 + top[1], (a[2] + b[2]) / 2.0];
        let layer = doc.add_layer(&format!("{name}_BORU_YAZI"), 0xFF80_C0FF);
        turned(doc, layer, mid, angle, &label);
    }
    lost
}

/// Bütün köşeleri kotluysa (0 = kot yok) 3B, değilse yaylı düz çoklu çizgi.
fn polyline(doc: &mut Document, layer: NameId, v: &[(P3, f64)]) {
    let mut v = v.to_vec();
    let [first, last] = [v[0].0, v[v.len() - 1].0];
    let closed = v.len() > 3 && hypot(first[0] - last[0], first[1] - last[1]) < 1e-3;
    if v.iter().all(|p| !p.0[2].is_nan() && p.0[2] != 0.0) {
        let mut points = vec![first];
        for w in v.windows(2) {
            let ((a, bulge), b) = (w[0], w[1].0);
            if bulge != 0.0 {
                let mut arc = vec![];
                bulge_arc(a[0], a[1], b[0], b[1], bulge, &mut arc);
                let n = arc.len() / 2 + 1;
                let z = |i: usize| a[2] + (b[2] - a[2]) * (i + 1) as f64 / n as f64;
                points.extend(arc.chunks_exact(2).enumerate().map(|(i, p)| [p[0], p[1], z(i)]));
            }
            points.push(b);
        }
        doc.push_polyline3(layer, &points);
        return;
    }
    if closed {
        v.pop();
    }
    let e = &mut doc.entities;
    e.push_f(0.0);
    v.iter().for_each(|(p, b)| e.push_fs(&[p[0], p[1], *b]));
    e.push_i(closed as i32);
    e.finish(Kind::LwPolyline, &Common::on(layer), e.len() as u32);
}

impl LandXml {
    pub fn document(&self) -> Document {
        let mut doc = Document::default();
        doc.ensure_layer0();
        let mut used = HashSet::new();
        // aynı adlı yüzeyler ayrı katmanda kalır ki karşılaştırılabilsin
        let mut own = |name: &str| {
            let base = sym_name(name);
            let names = std::iter::once(base.clone()).chain((2..).map(|i| format!("{base} ({i})")));
            names.into_iter().find(|n| used.insert(n.to_uppercase())).unwrap_or(base)
        };
        for (i, s) in self.surfaces.iter().enumerate() {
            let name = own(if s.name.trim().is_empty() { "YUZEY" } else { &s.name });
            let color = SURFACES[i % SURFACES.len()];
            if !s.faces.is_empty() {
                let c = Common::on(doc.add_layer(&name, color));
                let e = &mut doc.entities;
                for f in &s.faces {
                    f.iter().for_each(|v| e.push_fs(&s.points[*v as usize]));
                    e.push_i(0);
                    e.finish(Kind::Face3d, &c, e.len() as u32);
                }
            }
            for (lines, suffix) in [(&s.breaklines, "KIRIKLIK"), (&s.boundaries, "SINIR")] {
                if !lines.is_empty() {
                    let layer = doc.add_layer(&format!("{name}_{suffix}"), 0xFFFF_BF00);
                    let v = |l: &Vec<P3>| l.iter().map(|p| (*p, 0.0)).collect::<Vec<_>>();
                    lines.iter().for_each(|l| polyline(&mut doc, layer, &v(l)));
                }
            }
            // üçgensiz yüzey noktalarıyla gelir
            if s.faces.is_empty() && s.points.len() + s.source.len() > 0 {
                let layer = doc.add_layer(&format!("{name}_NOKTA"), color);
                for (k, p) in s.points.iter().chain(&s.source).enumerate() {
                    doc.push_point(layer, *p, &(k + 1).to_string(), "");
                }
            }
        }
        if !self.points.is_empty() {
            let [layer, names] = [doc.add_layer("NOKTA", 0xFFFF_FFFF), doc.add_layer("NOKTA_ADI", 0xFFFF_FF00)];
            for p in &self.points {
                doc.push_point(layer, p.p, &p.name, &p.code);
                text(&mut doc, names, p.p, &p.name);
            }
        }
        let mut lost = self.without_place;
        for (i, a) in self.alignments.iter().enumerate() {
            if a.elements.is_empty() {
                // eksenin yeri bilinmeden kesit yerleştirilemez
                lost += a.sections.len();
                continue;
            }
            let name = own(if a.name.trim().is_empty() { "GUZERGAH" } else { &a.name });
            let layer = doc.add_layer(&name, ROUTES[i % ROUTES.len()]);
            chains(&a.elements).iter().for_each(|v| polyline(&mut doc, layer, v));
            lost += sections(&mut doc, a, &name);
        }
        for n in self.networks.iter().filter(|n| !n.structures.is_empty()) {
            let name = own(if n.name.trim().is_empty() { "BORU_AGI" } else { &n.name });
            lost += network(&mut doc, n, &name);
        }
        for s in &self.shapes {
            let layer = match (s.kind, &s.layer) {
                (ShapeKind::Parcel, _) => doc.add_layer("PARSEL", 0xFF00_FF00),
                (ShapeKind::Feature, Some(l)) => doc.add_layer(&sym_name(l), 0xFFC0_C0C0),
                (ShapeKind::Feature, None) => doc.add_layer("CIZGI", 0xFFC0_C0C0),
            };
            chains(&s.elements).iter().for_each(|v| polyline(&mut doc, layer, v));
            if let Some(c) = s.center.filter(|_| s.kind == ShapeKind::Parcel && !s.name.is_empty()) {
                let layer = doc.add_layer("PARSEL_ADI", 0xFF00_FF00);
                text(&mut doc, layer, [c[0], c[1], f64::NAN], &s.name);
            }
        }
        doc.notes = self.notes(lost);
        doc.separate_surfaces = true;
        doc.unread = self.skipped.values().sum::<usize>() + lost;
        doc
    }

    /// Kullanıcının bilmesi gerekenler: birim çevrimi, okunmayan bölümler, noktası bulunamayan üçgenler.
    fn notes(&self, lost: usize) -> Vec<Note> {
        let mut out = vec![];
        let mut add = |code, args: Vec<String>| out.push(Note { code, args });
        if self.unit.1 != 1.0 {
            add("landxmlUnit", vec![self.unit.0.clone()]);
        }
        for s in self.surfaces.iter().filter(|s| s.missing > 0) {
            add("landxmlFaces", vec![s.name.clone(), s.missing.to_string()]);
        }
        if lost > 0 {
            add("landxmlPlace", vec![lost.to_string()]);
        }
        if !self.skipped.is_empty() {
            add("landxmlSkipped", vec![self.skipped.keys().cloned().collect::<Vec<_>>().join(", ")]);
        }
        out
    }
}
