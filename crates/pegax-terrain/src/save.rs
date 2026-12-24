//! Yüzeyin ve yolun yeni bir çizim olarak kaydı: 3B yüzler ve eşyükseltiler; yolun ekseni, kenarları, şev uçları. Açık çizim
//! değişmez.

use crate::road::Works;
use pegax_calc::road::Design;
use pegax_geom::math::{atan2, to_degrees};
use pegax_model::document::{Common, Kind, Layer, LayerState, NameId};
use pegax_model::Document;
use pegax_tin::analysis::Contour;
use pegax_tin::TinModel;

/// Noktalardan kurulan yüzeyin katmanı.
const SURFACE: &str = "ARAZI";
const CONTOURS: [&str; 2] = ["ESYUKSELTI_ARA", "ESYUKSELTI_ANA"];
const ROAD: [(&str, u32); 5] =
    [("YOL_EKSEN", 0xFFFF_0000), ("YOL_KENAR", 0xFFFF_FFFF), ("YOL_SEV", 0xFF00_FF00), ("YOL_KM", 0xFFFF_FF00), ("YOL_SOME", 0xFF80_8080)];

fn empty() -> Document {
    let mut doc = Document::default();
    doc.ensure_layer0();
    doc
}

fn layer(doc: &mut Document, name: &str, argb: u32) -> NameId {
    let color = argb as i32;
    let layer = Layer {
        name: name.into(),
        color,
        visible: true,
        lineweight: -3,
        saved: LayerState { color, ..Default::default() },
        linetype: None,
    };
    doc.layer_or_insert(name, || layer);
    doc.intern(name)
}

fn common(layer: NameId) -> Common {
    Common {
        layer,
        color: 256,
        true_color: None,
        lineweight: None,
        linetype: NameId::NONE,
        linetype_scale: 1.0,
        flags: 0,
        normal: [0.0, 0.0, 1.0],
        elevation: 0.0,
    }
}

/// `layers`: üçgen katmanlarının adları; boşsa bütün üçgenler [`SURFACE`] katmanına.
pub(crate) fn document(m: &TinModel, layers: &[String], contours: &[Contour]) -> Document {
    let mut doc = empty();
    let mut used: Vec<u32> = m.tri_layer.clone();
    used.sort_unstable();
    used.dedup();
    let name = |l: u32| layers.get(l as usize).map_or(SURFACE, |n| n.as_str());
    let ids: std::collections::HashMap<u32, NameId> = used.iter().map(|l| (*l, layer(&mut doc, name(*l), 0xFF00_8080))).collect();
    let [minor, major] = [layer(&mut doc, CONTOURS[0], 0xFF80_4000), layer(&mut doc, CONTOURS[1], 0xFFFF_BF00)];
    let mut c = common(NameId::NONE);
    let e = &mut doc.entities;
    for k in 0..m.triangle_count() {
        let [p, q, r] = m.corners(k).map(|v| m.world(v));
        [p, q, r, r].iter().for_each(|p| e.push_fs(p));
        e.push_i(0);
        c.layer = ids[&m.tri_layer[k]];
        e.finish(Kind::Face3d, &c, e.len() as u32);
    }
    for l in contours {
        let closed = l.points.len() > 3 && l.points.first() == l.points.last();
        e.push_f(l.level);
        l.points[..l.points.len() - closed as usize].iter().for_each(|p| e.push_fs(&[p[0], p[1], 0.0]));
        e.push_i(closed as i32);
        c.layer = if l.major { major } else { minor };
        e.finish(Kind::LwPolyline, &c, e.len() as u32);
    }
    doc
}

/// Eksen, kenarlar ve şev uçları kotlu 3B çoklu çizgi; some noktaları kotsuz; her 100 m'de km yazısı.
pub(crate) fn road(d: &Design, w: &Works) -> Document {
    let mut doc = empty();
    let [axis, edge, toe, km, tangents] = ROAD.map(|(n, c)| layer(&mut doc, n, c));
    let e = &mut doc.entities;
    let mut line = |l: NameId, points: &[[f64; 3]]| {
        if points.len() < 2 {
            return;
        }
        points.iter().for_each(|p| e.push_fs(&[p[0], p[1], p[2], 0.0]));
        // 3B çoklu çizgi; köşe bayrakları 32
        [8, 0, 0].into_iter().chain(points.iter().map(|_| 32)).for_each(|i| e.push_i(i));
        e.finish(Kind::Polyline, &common(l), e.len() as u32);
    };
    line(axis, &w.lines[0]);
    line(edge, &w.lines[1]);
    line(edge, &w.lines[2]);
    for t in &w.toes {
        // açık kalan şevde çizgi bölünür
        t.split(|p| p.iter().any(|v| v.is_nan())).for_each(|part| line(toe, part));
    }
    e.push_f(0.0);
    d.alignment.pis.iter().for_each(|p| e.push_fs(&[p[0], p[1], 0.0]));
    e.push_i(0);
    e.finish(Kind::LwPolyline, &common(tangents), e.len() as u32);
    let (a, height) = (&d.alignment, 2.0);
    for i in 0..=(a.length / 100.0) as usize {
        let s = i as f64 * 100.0;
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
        e.push_str(Some(&[&format!("{}+{:03}", i / 10, i % 10 * 100)]));
        e.finish(Kind::Text, &common(km), e.len() as u32);
    }
    doc
}
