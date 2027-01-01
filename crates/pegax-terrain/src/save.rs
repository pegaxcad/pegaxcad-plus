//! Yüzeyin ve yolun yeni bir çizim olarak kaydı: 3B yüzler ve eşyükseltiler; yolun ekseni, kenarları, şev uçları. Açık çizim
//! değişmez.

use crate::road::Works;
use crate::{Contours, Style};
use pegax_calc::road::Design;
use pegax_calc::station::multiples;
use pegax_geom::math::{atan2, to_degrees};
use pegax_model::document::{Common, Kind, NameId};
use pegax_model::Document;
use pegax_tin::{Tin, TinModel};

/// Noktalardan kurulan yüzeyin katmanı.
const SURFACE: &str = "ARAZI";
const CONTOURS: [&str; 2] = ["ESYUKSELTI_ARA", "ESYUKSELTI_ANA"];
const HALF: &str = "ESYUKSELTI_YARIM";
const LABELS: &str = "ESYUKSELTI_KOT";
const ROAD: [(&str, u32); 5] =
    [("YOL_EKSEN", 0xFFFF_0000), ("YOL_KENAR", 0xFFFF_FFFF), ("YOL_SEV", 0xFF00_FF00), ("YOL_KM", 0xFFFF_FF00), ("YOL_SOME", 0xFF80_8080)];
/// Yalnız palyeli yolda açılan katman.
const BENCH: (&str, u32) = ("YOL_PALYE", 0xFF00_FFFF);

fn empty() -> Document {
    let mut doc = Document::default();
    doc.ensure_layer0();
    doc
}

/// `layers`: üçgen katmanlarının adları; boşsa bütün üçgenler [`SURFACE`] katmanına.
pub(crate) fn document(m: &TinModel, layers: &[String], contours: &Contours) -> Document {
    let mut doc = empty();
    let mut used: Vec<u32> = m.tri_layer.clone();
    used.sort_unstable();
    used.dedup();
    let name = |l: u32| layers.get(l as usize).map_or(SURFACE, |n| n.as_str());
    let ids: std::collections::HashMap<u32, NameId> = used.iter().map(|l| (*l, doc.add_layer(name(*l), 0xFF00_8080))).collect();
    faces(&mut doc, m, |l| ids[&l]);
    lines(&mut doc, contours, &Style::default());
    doc
}
fn faces(doc: &mut Document, m: &TinModel, layer: impl Fn(u32) -> NameId) {
    let mut c = Common::on(NameId::NONE);
    let e = &mut doc.entities;
    for k in 0..m.triangle_count() {
        let [p, q, r] = m.corners(k).map(|v| m.world(v));
        [p, q, r, r].iter().for_each(|p| e.push_fs(p));
        e.push_i(0);
        c.layer = layer(m.tri_layer[k]);
        e.finish(Kind::Face3d, &c, e.len() as u32);
    }
}
/// Üçgenler tek katmanda; katman adı boşsa [`SURFACE`].
pub fn model(t: &Tin, layer: &str) -> Document {
    let mut doc = empty();
    let l = doc.add_layer(if layer.trim().is_empty() { SURFACE } else { layer.trim() }, 0xFF00_8080);
    faces(&mut doc, &t.m, |_| l);
    doc
}
/// Eğriler ve kot yazıları, stilin rengi ve kalınlığıyla.
pub(crate) fn contours(c: &Contours, style: &Style) -> Document {
    let mut doc = empty();
    lines(&mut doc, c, style);
    if !c.labels.is_empty() {
        let l = doc.add_layer(LABELS, 0xFF00_0000 | style.colors[1].unwrap_or(0xFF_BF00));
        let e = &mut doc.entities;
        for t in &c.labels {
            // ortalı yazı: yerleştirme ve hizalama noktası aynıdır
            e.push_fs(&[t.x, t.y, 0.0, t.height, t.rot_deg, 1.0, 0.0, t.x, t.y]);
            [1, 2, 1, NameId::NONE.0 as i32, 0].iter().for_each(|v| e.push_i(*v));
            e.push_str(Some(&[&t.text]));
            e.finish(Kind::Text, &Common::on(l), e.len() as u32);
        }
    }
    doc
}
fn lines(doc: &mut Document, contours: &Contours, style: &Style) {
    let color = |k: usize, own: u32| 0xFF00_0000 | style.colors[k].unwrap_or(own);
    let [minor, major] = [doc.add_layer(CONTOURS[0], color(0, 0x80_4000)), doc.add_layer(CONTOURS[1], color(1, 0xFF_BF00))];
    let half = if contours.half.is_empty() { minor } else { doc.add_layer(HALF, color(2, 0x60_4000)) };
    let mut c = Common::on(NameId::NONE);
    let e = &mut doc.entities;
    for (l, own) in contours.lines.iter().map(|l| (l, None)).chain(contours.half.iter().map(|l| (l, Some(half)))) {
        let closed = l.points.len() > 3 && l.points.first() == l.points.last();
        e.push_f(l.level);
        l.points[..l.points.len() - closed as usize].iter().for_each(|p| e.push_fs(&[p[0], p[1], 0.0]));
        e.push_i(closed as i32);
        c.layer = own.unwrap_or(if l.major { major } else { minor });
        let w = style.weights[if own.is_some() { 2 } else { l.major as usize }];
        if w > 0 {
            c.lineweight = Some(w as i32);
        }
        e.finish(Kind::LwPolyline, &c, e.len() as u32);
    }
}

/// 100 m'nin `i` katı: 12+300; başlangıçtan önce −0+100.
fn km_label(i: i64) -> String {
    let n = i.abs();
    format!("{}{}+{:03}", if i < 0 { "-" } else { "" }, n / 10, n % 10 * 100)
}

/// Santimetreye yuvarlanmış istasyon: 12+487.30
fn exact(s: f64) -> String {
    let c = (s.abs() * 100.0).round() as i64;
    format!("{}{}+{:03}.{:02}", if s < 0.0 && c > 0 { "-" } else { "" }, c / 100_000, c / 100 % 1000, c % 100)
}

/// Eksen, kenarlar, şev uçları ve palye kenarları kotlu 3B çoklu çizgi; some noktaları kotsuz; her 100 m'de ve istasyon eşitliğinde km yazısı.
pub(crate) fn road(d: &Design, w: &Works) -> Document {
    let mut doc = empty();
    let [axis, edge, toe, km, tangents] = ROAD.map(|(n, c)| doc.add_layer(n, c));
    let mut line = |l: NameId, points: &[[f64; 3]]| doc.push_polyline3(l, points);
    line(axis, &w.lines[0]);
    line(edge, &w.lines[1]);
    line(edge, &w.lines[2]);
    for t in &w.toes {
        // açık kalan şevde çizgi bölünür
        t.split(|p| p.iter().any(|v| v.is_nan())).for_each(|part| line(toe, part));
    }
    if !w.benches.is_empty() {
        let bench = doc.add_layer(BENCH.0, BENCH.1);
        w.benches.iter().for_each(|l| doc.push_polyline3(bench, l));
    }
    let e = &mut doc.entities;
    e.push_f(0.0);
    d.alignment.pis.iter().for_each(|p| e.push_fs(&[p[0], p[1], 0.0]));
    e.push_i(0);
    e.finish(Kind::LwPolyline, &Common::on(tangents), e.len() as u32);
    let (a, height) = (&d.alignment, 2.0);
    // yuvarlak km'ler ve istasyon eşitlikleri; yolun başı tam 100 m'de olmayabilir
    let regions = d.regions();
    let near = |s: f64| d.equations.iter().any(|e| (e.at - s).abs() < 0.01);
    let round = multiples(&regions, 100.0).filter(|m| !near(m.1)).map(|(k, s)| (s, km_label(k as i64)));
    let jump = regions.windows(2).map(|r| (r[0].to, format!("{} = {}", exact(r[0].shown(r[0].to)), exact(r[1].shown(r[1].from)))));
    for (s, text) in round.chain(jump) {
        let (at, side) = (a.at(s), d.sides(s)[0]);
        // sol kenarın dışında, eksene dik
        let p = at.aside(-(d.half_width(&side) + height));
        let angle = to_degrees(atan2(at.u[0], -at.u[1]));
        e.push_fs(&[p[0], p[1], d.profile.z(s), height, angle, 1.0, 0.0, 0.0, 0.0]);
        e.push_i(0);
        e.push_i(0);
        e.push_i(0);
        e.push_i(NameId::NONE.0 as i32);
        e.push_i(0);
        e.push_str(Some(&[&text]));
        e.finish(Kind::Text, &Common::on(km), e.len() as u32);
    }
    doc
}
