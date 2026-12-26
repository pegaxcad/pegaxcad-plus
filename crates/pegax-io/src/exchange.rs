//! Alışveriş dosyasındaki nesnelerin çizim karşılığı ([`pegax_exchange`]). Ad ve alanlar nesnenin kullanıcı alanlarına
//! gider; çizgi ve alanın adı ayrıca `KML · Adlar` katmanında yazı olur (`KmlReader.kt`'deki yer ve boyla).

use pegax_crs::Crs;
use pegax_exchange::{Collection, Geometry, GEOGRAPHIC, P3};
use pegax_model::hatch::Hatch;
use pegax_model::{Document, Entity, Kind};

/// Çizgi ve alan adlarının katmanı (hakemin adıyla).
pub const NAMES: &str = "KML · Adlar";
/// Nokta kodunun ve adsız nesne adının alanları.
pub const CODE: &str = "KOD";
pub const NAME: &str = "AD";
/// Yazı olarak yazılmış nokta: boyu (m) ve açısı (derece).
pub const TEXT: [&str; 2] = ["YAZI_BOYU", "YAZI_ACISI"];
/// Alan, sınırı ayrıca çizilmemiş bir taramadır.
pub const HATCH: &str = "TARAMA";
const WHITE: u32 = 0xFF_FFFF;

/// Dosyanın kendi sistemi projeksiyon değilse çizimin sistemi: TUREF 3° dilimi, dışındaysa UTM.
pub fn system(c: &Collection) -> Option<i32> {
    if c.epsg != Some(GEOGRAPHIC) {
        return c.epsg.filter(|e| pegax_crs::by_epsg(*e).is_some());
    }
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for p in c.features.iter().flat_map(|f| f.geometry.points()) {
        b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
    }
    let (lon, lat) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let turef = 5253 + (pegax_crs::suggested_meridian(lon) - 27) / 3;
    let inside = (5253..5260).contains(&turef) && pegax_crs::by_epsg(turef).is_some_and(|c| c.contains(lat, lon));
    Some(if inside { turef } else { pegax_crs::utm_epsg(lat, lon) })
}

/// Çizime eklenecek nesneler; katman adları içindedir. `to`: çizimin sistemi (dosyanınki bilinmiyorsa koordinat değişmez).
/// İkinci değer: sistemin dışında kaldığı için alınmayan nesne sayısı.
pub fn entities(c: &Collection, to: Option<&Crs>) -> (Vec<Entity>, usize) {
    let from = c.epsg.filter(|e| *e != GEOGRAPHIC).and_then(pegax_crs::by_epsg);
    let geographic = c.epsg == Some(GEOGRAPHIC);
    let place = |p: P3| {
        let [x, y] = match to {
            Some(to) if geographic => to.forward(p[1], p[0]),
            Some(to) => from.filter(|f| f.epsg != to.epsg).map_or([p[0], p[1]], |f| f.transform(to, p[0], p[1])),
            None => [p[0], p[1]],
        };
        [x, y, p[2]]
    };
    let mut out = vec![];
    let mut labels: Vec<([f64; 2], String)> = vec![];
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    let mut lost = 0;
    for f in &c.features {
        let g = f.geometry.clone().map(&mut |p| place(p));
        if g.points().any(|p| !(p[0].is_finite() && p[1].is_finite())) {
            lost += 1;
            continue;
        }
        for p in g.points() {
            b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
        }
        let field = |k: &str| f.data.iter().find(|d| d.0 == k).map(|d| d.1.clone());
        let own = |mut e: Entity, color: Option<u32>, skip: &[&str]| {
            e.layer = Some(layer(&f.layer));
            e.true_color = color;
            e.data = f.data.iter().filter(|d| !skip.contains(&&d.0[..])).cloned().collect();
            e
        };
        match g {
            Geometry::Point(p) => {
                if let Some(h) = field(TEXT[0]).and_then(|h| h.parse::<f64>().ok()).filter(|h| *h > 0.0) {
                    let rot = field(TEXT[1]).and_then(|r| r.parse().ok()).unwrap_or(0.0);
                    out.push(own(text(p, h, rot, &f.name, [0, 0]), f.color, &TEXT));
                    continue;
                }
                let mut e = own(Entity::new(Kind::Point, p.to_vec(), vec![]), f.color, &[CODE]);
                let some = |s: String| Some(s).filter(|s| !s.is_empty());
                e.s = vec![some(f.name.clone()), field(CODE).and_then(some)];
                out.push(e);
            }
            Geometry::Line(l) => {
                if !f.name.is_empty() {
                    let p = l[l.len() / 2];
                    labels.push(([p[0], p[1]], f.name.clone()));
                }
                out.push(named(own(line(&l, false), f.color, &[]), &f.name));
            }
            Geometry::Area(r) => {
                if r.is_empty() || r[0].len() < 2 {
                    lost += 1;
                    continue;
                }
                let only = field(HATCH).is_some();
                if !only {
                    out.extend(r.iter().map(|r| named(own(line(r, true), f.color, &[]), &f.name)));
                }
                if let Some(c) = f.fill {
                    let mut e = own(Entity::new(Kind::Hatch, vec![0.0], vec![]), Some(c), &[HATCH]);
                    let loops: Vec<Vec<f64>> = r.iter().map(|r| r.iter().flat_map(|p| [p[0], p[1]]).collect()).collect();
                    let flags = (0..loops.len()).map(|k| if k == 0 { 3 } else { 2 }).collect();
                    e.hatch = Some(Hatch { loops, loop_flags: flags, solid: true, name: "SOLID".into(), ..Default::default() });
                    out.push(if only { named(e, &f.name) } else { Entity { data: vec![], ..e } });
                }
                if let Some(p) = centroid(&r[0]).filter(|_| !f.name.is_empty() && !only) {
                    labels.push((p, f.name.clone()));
                }
            }
        }
    }
    // etiket boyu çizimin büyüklüğüne göre (hakem)
    let size = (b[2] - b[0]).max(b[3] - b[1]);
    let height = if size.is_finite() && size > 0.0 { size / 600.0 } else { 1.0 }.clamp(0.3, 20.0);
    for (p, s) in labels {
        let mut e = text([p[0], p[1], f64::NAN], height, 0.0, &s, [1, 2]);
        e.layer = Some(NAMES.into());
        out.push(e);
    }
    (out, lost)
}

/// Dosya tek başına açılınca çizimi.
pub fn document(c: &Collection) -> Document {
    let mut doc = Document::default();
    doc.ensure_layer0();
    let epsg = system(c);
    let (list, lost) = entities(c, epsg.and_then(pegax_crs::by_epsg));
    for e in &list {
        let color = e.true_color.filter(|c| *c != 0).unwrap_or(WHITE);
        doc.add_layer(e.layer.as_deref().unwrap_or("0"), 0xFF00_0000 | color);
        doc.push(e);
    }
    doc.unread = (c.skipped + lost) as _;
    doc.system = epsg;
    doc
}

fn layer(s: &str) -> String {
    let s = pegax_model::export::sym_name(s);
    if s.trim().is_empty() {
        "0".into()
    } else {
        s
    }
}
fn named(mut e: Entity, name: &str) -> Entity {
    if !name.is_empty() {
        e.data.insert(0, (NAME.into(), name.into()));
    }
    e
}
/// Tek satır yazı.
fn text(p: P3, height: f64, rot: f64, s: &str, align: [i32; 2]) -> Entity {
    let second = align != [0, 0];
    let f = vec![p[0], p[1], p[2], height, rot, 1.0, 0.0, p[0], p[1]];
    let mut e = Entity::new(Kind::Text, f, vec![align[0], align[1], second as i32, -1, align[1]]);
    e.s = vec![Some(s.to_owned())];
    e
}
/// Kotları aynıysa düz, değilse üç boyutlu çoklu çizgi. Üç boyutluda kotu bilinmeyen köşe, iki yanındaki bilinenin arasındadır.
fn line(r: &[P3], closed: bool) -> Entity {
    let same = |a: f64, b: f64| a == b || a.is_nan() && b.is_nan();
    if r.iter().all(|p| same(p[2], r[0][2])) {
        let mut f = vec![if r[0][2].is_nan() { 0.0 } else { r[0][2] }];
        r.iter().for_each(|p| f.extend([p[0], p[1], 0.0]));
        return Entity::new(Kind::LwPolyline, f, vec![closed as i32]);
    }
    let known: Vec<usize> = (0..r.len()).filter(|k| r[*k][2].is_finite()).collect();
    let level = |k: usize| {
        let (a, b) = (known.iter().rev().find(|i| **i <= k), known.iter().find(|i| **i >= k));
        match (a, b) {
            (Some(a), Some(b)) if a != b => r[*a][2] + (r[*b][2] - r[*a][2]) * (k - a) as f64 / (b - a) as f64,
            (Some(a), _) | (_, Some(a)) => r[*a][2],
            _ => 0.0,
        }
    };
    let f = (0..r.len()).flat_map(|k| [r[k][0], r[k][1], level(k), 0.0]).collect();
    let mut i = vec![8 | closed as i32, 0, 0];
    i.extend(r.iter().map(|_| 32));
    Entity::new(Kind::Polyline, f, i)
}
fn centroid(r: &[P3]) -> Option<[f64; 2]> {
    let (mut a, mut x, mut y) = (0.0, 0.0, 0.0);
    // büyük koordinatta basamak yitmesin
    let o = r[0];
    for (k, p) in r.iter().enumerate() {
        let q = r[(k + 1) % r.len()];
        let (p, q) = ([p[0] - o[0], p[1] - o[1]], [q[0] - o[0], q[1] - o[1]]);
        let c = p[0] * q[1] - q[0] * p[1];
        a += c;
        x += (p[0] + q[0]) * c;
        y += (p[1] + q[1]) * c;
    }
    (a.abs() >= 1e-12).then(|| [o[0] + x / (3.0 * a), o[1] + y / (3.0 * a)])
}
