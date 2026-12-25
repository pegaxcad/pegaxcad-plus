//! KML hakemi: `KmlReader.kt`'nin ürettiği DXF ile Rust'ın çizimi. Nesneler sırasıyla, katman, ad, renk ve koordinatları bit
//! bit karşılaştırılır.
//!
//! Bilinçli ayrılıklar: hakem çizgi ve alanın kotunu atar; taramada yalnız dış sınırı yazar; alan etiketinin yerini büyük
//! koordinatla hesapladığından son basamakları yitirir (`LABEL`); katman adındaki `/` DWG'de geçersizdir, Rust `_` yapar;
//! tek başına halkanın adı hakemde ortadaki köşesine, Rust'ta (halka alandır) ağırlık merkezine yazılır.

use pegax_model::{Document, Entity, Kind};
use std::path::{Path, PathBuf};

/// Hakemin KML'i çevirdiği sistem (30° dilimi).
const EPSG: i32 = 5254;
/// Etiket yerinin payı, m.
const LABEL: f64 = 0.01;

#[derive(Debug, PartialEq)]
struct Item {
    kind: &'static str,
    layer: String,
    color: Option<u32>,
    text: Option<String>,
    closed: bool,
    at: Vec<f64>,
}

fn item(e: &Entity) -> Item {
    let every = |from: usize, step: usize| e.f[from..].chunks_exact(step).flat_map(|c| [c[0], c[1]]).collect();
    let (kind, closed, at): (_, _, Vec<f64>) = match e.kind {
        Kind::Point => ("nokta", false, vec![e.f[0], e.f[1], if e.f[2].is_nan() { 0.0 } else { e.f[2] }]),
        Kind::LwPolyline => ("çizgi", e.i[0] & 1 != 0, every(1, 3)),
        Kind::Polyline => ("çizgi", e.i[0] & 1 != 0, every(0, 4)),
        Kind::Text => ("yazı", false, vec![e.f[0], e.f[1], e.f[3]]),
        Kind::Hatch => ("tarama", true, e.hatch.as_ref().and_then(|h| h.loops.first().cloned()).unwrap_or_default()),
        _ => ("öteki", false, e.f.clone()),
    };
    let text = matches!(e.kind, Kind::Point | Kind::Text).then(|| e.s.first().cloned().flatten()).flatten();
    let layer = pegax_model::export::sym_name(e.layer.as_deref().unwrap_or_default());
    Item { kind, layer, color: e.true_color, text, closed, at }
}

fn all(d: &Document) -> Vec<Item> {
    (0..d.entities.len()).map(|i| item(&Entity::of(d, &d.entities.get(i)))).collect()
}

fn differs(a: &Item, b: &Item) -> bool {
    if a.kind != "yazı" || a.kind != b.kind {
        return a != b;
    }
    let near = a.at.iter().zip(&b.at).all(|(x, y)| (x - y).abs() <= LABEL);
    !(near && a.layer == b.layer && a.text == b.text)
}

/// `refs`'teki `<ad>.kml.dxf` dosyaları `files` ile.
pub fn compare(refs: &Path, files: &[PathBuf]) -> Result<bool, String> {
    let to = pegax_crs::by_epsg(EPSG).ok_or("sistem yok")?;
    let mut ok = true;
    for f in files {
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        let bytes = std::fs::read(f).map_err(|e| format!("{name}: {e}"))?;
        let dxf = std::fs::read(refs.join(format!("{name}.kml.dxf"))).map_err(|e| format!("{name}: hakem çıktısı: {e}"))?;
        let want = all(&pegax_dxf::read(&dxf).map_err(|e| format!("{name}: {e:?}"))?);
        let read = pegax_exchange::kml::read(&bytes).map_err(|e| format!("{name}: {e:?}"))?;
        let got: Vec<Item> = pegax_io::exchange::entities(&read, Some(to)).0.iter().map(item).collect();
        let bad = want.iter().zip(&got).filter(|(a, b)| differs(a, b)).take(3).collect::<Vec<_>>();
        let same = bad.is_empty() && want.len() == got.len() && !want.is_empty();
        println!("{} KML {name}: hakemde {}, Rust'ta {} nesne", if same { "✓" } else { "✗" }, want.len(), got.len());
        bad.iter().for_each(|(a, b)| println!("    hakem {a:?}\n    Rust  {b:?}"));
        ok &= same;
    }
    Ok(ok)
}
