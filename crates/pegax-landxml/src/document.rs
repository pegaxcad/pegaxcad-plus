//! Dosyanın çizime çevrilmesi: üçgenler yüzeyin, güzergâhlar kendi adındaki katmana.

use crate::route::Arc;
use crate::{Element, LandXml, ShapeKind, P3};
use pegax_geom::arc::bulge_arc;
use pegax_geom::math::{atan2, cos, hypot, sin, tan};
use pegax_model::document::{Common, Kind, NameId, Note};
use pegax_model::export::sym_name;
use pegax_model::Document;
use std::collections::HashSet;
use std::f64::consts::PI;

const SURFACES: [u32; 4] = [0xFF00_8080, 0xFF80_4000, 0xFF00_80FF, 0xFF80_8000];
const ROUTES: [u32; 4] = [0xFFFF_0000, 0xFFFF_00FF, 0xFFFF_8000, 0xFF80_80FF];
const TEXT: f64 = 1.0;
/// Klotoidin kirişten sapması.
const TOLERANCE: f64 = 0.005;

fn text(doc: &mut Document, layer: NameId, p: P3, s: &str) {
    let e = &mut doc.entities;
    e.push_fs(&[p[0], p[1], if p[2].is_nan() { 0.0 } else { p[2] }, TEXT, 0.0, 1.0, 0.0, 0.0, 0.0]);
    [0, 0, 0, NameId::NONE.0 as i32, 0].into_iter().for_each(|i| e.push_i(i));
    e.push_str(Some(&[s]));
    e.finish(Kind::Text, &Common::on(layer), e.len() as u32);
}

/// Geçiş eğrisi: eğriliği baştan sona doğrusal değişir. Uçtaki küçük kapanma farkı boyunca dağıtılır.
fn spiral(a: P3, b: P3, pi: P3, length: f64, r: [f64; 2], left: bool) -> Vec<P3> {
    let dir = if left { 1.0 } else { -1.0 };
    let [k0, k1] = r.map(|r| dir / r);
    let sharpest = k0.abs().max(k1.abs()).max(1e-12);
    let n = (length / (8.0 * TOLERANCE / sharpest).sqrt()).ceil().clamp(2.0, 2000.0) as usize;
    let h = length / n as f64;
    let start = atan2(pi[1] - a[1], pi[0] - a[0]);
    let angle = |s: f64| start + k0 * s + (k1 - k0) * s * s / (2.0 * length);
    let mut p = vec![[a[0], a[1]]];
    // üç noktalı Gauss
    const G: [(f64, f64); 3] = [(-0.774_596_669_241_483_4, 5.0 / 18.0), (0.0, 8.0 / 18.0), (0.774_596_669_241_483_4, 5.0 / 18.0)];
    for i in 0..n {
        let mut q = p[i];
        for (x, w) in G {
            let t = angle((i as f64 + 0.5 + x / 2.0) * h);
            q = [q[0] + w * h * cos(t), q[1] + w * h * sin(t)];
        }
        p.push(q);
    }
    let miss = [b[0] - p[n][0], b[1] - p[n][1]];
    let at = |i: usize| i as f64 / n as f64;
    p.iter().enumerate().map(|(i, p)| [p[0] + miss[0] * at(i), p[1] + miss[1] * at(i), a[2] + (b[2] - a[2]) * at(i)]).collect()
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
                spiral(*a, *b, *pi, *length, *r, *left).into_iter().map(|p| (p, 0.0)).collect()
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
        for (i, a) in self.alignments.iter().enumerate().filter(|a| !a.1.elements.is_empty()) {
            let layer = doc.add_layer(&own(if a.name.trim().is_empty() { "GUZERGAH" } else { &a.name }), ROUTES[i % ROUTES.len()]);
            chains(&a.elements).iter().for_each(|v| polyline(&mut doc, layer, v));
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
        doc.notes = self.notes();
        doc.separate_surfaces = true;
        doc.unread = self.skipped.values().sum::<usize>() + self.without_place;
        doc
    }

    /// Kullanıcının bilmesi gerekenler: birim çevrimi, okunmayan bölümler, noktası bulunamayan üçgenler.
    fn notes(&self) -> Vec<Note> {
        let mut out = vec![];
        let mut add = |code, args: Vec<String>| out.push(Note { code, args });
        if self.unit.1 != 1.0 {
            add("landxmlUnit", vec![self.unit.0.clone()]);
        }
        for s in self.surfaces.iter().filter(|s| s.missing > 0) {
            add("landxmlFaces", vec![s.name.clone(), s.missing.to_string()]);
        }
        if self.without_place > 0 {
            add("landxmlPlace", vec![self.without_place.to_string()]);
        }
        if !self.skipped.is_empty() {
            add("landxmlSkipped", vec![self.skipped.keys().cloned().collect::<Vec<_>>().join(", ")]);
        }
        out
    }
}
