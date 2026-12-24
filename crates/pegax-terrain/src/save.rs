//! Yüzeyin yeni bir çizim olarak kaydı: 3B yüzler ve eşyükseltiler. Açık çizim değişmez.

use pegax_model::document::{Common, Kind, Layer, LayerState, NameId};
use pegax_model::Document;
use pegax_tin::analysis::Contour;
use pegax_tin::TinModel;

/// Noktalardan kurulan yüzeyin katmanı.
const SURFACE: &str = "ARAZI";
const CONTOURS: [&str; 2] = ["ESYUKSELTI_ARA", "ESYUKSELTI_ANA"];

/// `layers`: üçgen katmanlarının adları; boşsa bütün üçgenler [`SURFACE`] katmanına.
pub(crate) fn document(m: &TinModel, layers: &[String], contours: &[Contour]) -> Document {
    let mut doc = Document::default();
    doc.ensure_layer0();
    let mut add = |name: &str, argb: u32| {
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
    };
    let mut used: Vec<u32> = m.tri_layer.clone();
    used.sort_unstable();
    used.dedup();
    let name = |l: u32| layers.get(l as usize).map_or(SURFACE, |n| n.as_str());
    let ids: std::collections::HashMap<u32, NameId> = used.iter().map(|l| (*l, add(name(*l), 0xFF00_8080))).collect();
    let [minor, major] = [add(CONTOURS[0], 0xFF80_4000), add(CONTOURS[1], 0xFFFF_BF00)];

    let mut c = Common {
        layer: NameId::NONE,
        color: 256,
        true_color: None,
        lineweight: None,
        linetype: NameId::NONE,
        linetype_scale: 1.0,
        flags: 0,
        normal: [0.0, 0.0, 1.0],
        elevation: 0.0,
    };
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
