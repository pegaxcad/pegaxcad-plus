//! GeoJSON (RFC 7946). Koordinat WGS84 boylam ve enlemdir; eski dosyalardaki `crs` üyesinden EPSG kodu okunur. Yazarken
//! dış halka saat yönünün tersine döner. Katman, ad ve renk `layer`, `name` ve `color` özellikleridir.

use crate::{open_ring, ring_area, Collection, Error, Feature, Geometry, GEOGRAPHIC, P3};
use serde_json::{json, Map, Value};

const LAYER: [&str; 4] = ["layer", "Layer", "katman", "KATMAN"];
const NAME: [&str; 6] = ["name", "Name", "NAME", "ad", "AD", "no"];

pub fn is_geojson(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&b[..b.len().min(65_536)]);
    const TYPES: [&str; 9] = [
        "FeatureCollection",
        "Feature",
        "Point",
        "MultiPoint",
        "LineString",
        "MultiLineString",
        "Polygon",
        "MultiPolygon",
        "GeometryCollection",
    ];
    head.contains("\"type\"") && TYPES.iter().any(|t| head.contains(&format!("\"{t}\"")))
}

pub fn read(bytes: &[u8]) -> Result<Collection, Error> {
    let text = std::str::from_utf8(bytes).map_err(|_| Error::Broken)?.trim_start_matches('\u{feff}');
    let v: Value = serde_json::from_str(text).map_err(|_| Error::Broken)?;
    let mut out = Collection { epsg: Some(epsg(&v).unwrap_or(GEOGRAPHIC)), ..Default::default() };
    match v["type"].as_str() {
        Some("FeatureCollection") => v["features"].as_array().ok_or(Error::Broken)?.iter().for_each(|f| feature(f, &mut out)),
        Some("Feature") => feature(&v, &mut out),
        Some(_) => feature(&json!({ "geometry": v }), &mut out),
        None => return Err(Error::Broken),
    }
    if out.features.is_empty() {
        return Err(Error::Empty);
    }
    Ok(out)
}

/// `{"crs": {"properties": {"name": "urn:ogc:def:crs:EPSG::5254"}}}`; CRS84 coğrafidir.
fn epsg(v: &Value) -> Option<i32> {
    let name = v["crs"]["properties"]["name"].as_str()?;
    name.rsplit(':').next()?.parse().ok()
}

fn feature(v: &Value, out: &mut Collection) {
    let empty = Map::new();
    let p = v["properties"].as_object().unwrap_or(&empty);
    let text = |v: &Value| match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let find = |keys: &[&'static str]| keys.iter().copied().find(|k| p.get(*k).is_some_and(|v| v.is_string() || v.is_number()));
    let (layer, name) = (find(&LAYER), find(&NAME));
    let color = |k: &str| u32::from_str_radix(p.get(k)?.as_str()?.strip_prefix('#')?, 16).ok().filter(|c| *c <= 0xFF_FFFF);
    let f = Feature {
        layer: layer.map_or(String::new(), |k| text(&p[k])),
        name: name.map_or(String::new(), |k| text(&p[k])),
        data: p
            .iter()
            .filter(|(k, v)| Some(&k[..]) != layer && Some(&k[..]) != name && !["color", "fill"].contains(&&k[..]) && !v.is_null())
            .map(|(k, v)| (k.clone(), text(v)))
            .collect(),
        color: color("color"),
        fill: color("fill"),
        geometry: Geometry::Line(vec![]),
    };
    let before = out.features.len();
    geometry(&v["geometry"], &mut |g| out.features.push(Feature { geometry: g, ..f.clone() }), 0);
    out.skipped += usize::from(out.features.len() == before);
}

fn position(v: &Value) -> Option<P3> {
    let a = v.as_array()?;
    let n = |k: usize| a.get(k).and_then(Value::as_f64);
    Some([n(0)?, n(1)?, n(2).unwrap_or(f64::NAN)])
}
fn line(v: &Value) -> Vec<P3> {
    v.as_array().into_iter().flatten().filter_map(position).collect()
}
fn area(v: &Value) -> Option<Geometry> {
    let rings: Vec<Vec<P3>> = v.as_array()?.iter().map(|r| open_ring(line(r))).collect();
    (rings.first()?.len() >= 3).then(|| Geometry::Area(rings.into_iter().filter(|r| r.len() >= 3).collect()))
}
fn geometry(v: &Value, push: &mut dyn FnMut(Geometry), depth: usize) {
    let c = &v["coordinates"];
    let each = c.as_array().into_iter().flatten();
    let path = |v: &Value| Some(Geometry::Line(line(v))).filter(|g| g.points().count() >= 2);
    match v["type"].as_str() {
        Some("Point") => position(c).map(Geometry::Point).into_iter().for_each(push),
        Some("MultiPoint") => each.filter_map(position).map(Geometry::Point).for_each(push),
        Some("LineString") => path(c).into_iter().for_each(push),
        Some("MultiLineString") => each.filter_map(path).for_each(push),
        Some("Polygon") => area(c).into_iter().for_each(push),
        Some("MultiPolygon") => each.filter_map(area).for_each(push),
        Some("GeometryCollection") if depth < 20 => {
            for g in v["geometries"].as_array().into_iter().flatten() {
                geometry(g, &mut *push, depth + 1);
            }
        }
        _ => {}
    }
}

/// `epsg` 4326 değilse eski `crs` üyesi yazılır (RFC 7946'nın dışındadır ama GIS programları okur).
pub fn write(features: &[Feature], epsg: i32) -> String {
    let at = |p: &P3| if p[2].is_finite() { json!([p[0], p[1], p[2]]) } else { json!([p[0], p[1]]) };
    let items = features.iter().map(|f| {
        let geometry = match &f.geometry {
            Geometry::Point(p) => json!({ "type": "Point", "coordinates": at(p) }),
            Geometry::Line(l) => json!({ "type": "LineString", "coordinates": l.iter().map(at).collect::<Vec<_>>() }),
            Geometry::Area(r) => {
                let ring = |(k, r): (usize, &Vec<P3>)| {
                    let mut r = r.clone();
                    if (ring_area(&r) > 0.0) != (k == 0) {
                        r.reverse();
                    }
                    r.push(r[0]);
                    r.iter().map(at).collect::<Vec<_>>()
                };
                json!({ "type": "Polygon", "coordinates": r.iter().enumerate().filter(|r| !r.1.is_empty()).map(ring).collect::<Vec<_>>() })
            }
        };
        let mut p: Map<String, Value> = f.data.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        p.insert("layer".into(), json!(f.layer));
        if !f.name.is_empty() {
            p.insert("name".into(), json!(f.name));
        }
        for (k, c) in [("color", f.color), ("fill", f.fill)] {
            if let Some(c) = c {
                p.insert(k.into(), json!(format!("#{c:06x}")));
            }
        }
        json!({ "type": "Feature", "properties": p, "geometry": geometry }).to_string()
    });
    let crs = if epsg == GEOGRAPHIC {
        String::new()
    } else {
        format!("\"crs\":{{\"type\":\"name\",\"properties\":{{\"name\":\"urn:ogc:def:crs:EPSG::{epsg}\"}}}},\n")
    };
    format!("{{\"type\":\"FeatureCollection\",\n{crs}\"features\":[\n{}\n]}}\n", items.collect::<Vec<_>>().join(",\n"))
}
