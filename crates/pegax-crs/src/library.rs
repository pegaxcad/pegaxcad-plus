//! EPSG kütüphanesi: `"CRS1"` + zlib(UTF-8 satırlar):
//! `epsg|ad|yöntem|a|1/f|parametreler (EPSG kodu=değer)|WGS84 Helmert (tür,tx,ty,tz,rx,ry,rz,ds,doğruluk)|güney,kuzey,batı,doğu|alan|datum`.
//!
//! GNSS konumu WGS84 kabul edilir; Helmert'i olan eski datumlara (ED50, OSGB36…) çevrilir. ITRF tabanlı güncel
//! datumlarda (TUREF, ETRS89…) düzeltme zaten o datumda verildiği için dönüşüm uygulanmaz.

use crate::proj::{Ellipsoid, Projection};
use pegax_geom::math::{atan2, cos, hypot, sin, to_degrees, to_radians};
use std::collections::HashMap;
use std::sync::OnceLock;

pub(crate) const WGS84: (f64, f64) = (6378137.0, 298.257223563);
static DATA: &[u8] = include_bytes!("../../../kaynak/data/crslib.bin");

/// WGS84'e yedi parametreli dönüşüm: ötelemeler m, dönüklükler yay saniyesi, ölçek ppm.
#[derive(Clone, Debug, PartialEq)]
pub struct Helmert {
    /// dönüklükler koordinat çerçevesi (EPSG 9607) kuralında; değilse konum vektörü (9606)
    pub frame: bool,
    pub t: [f64; 3],
    pub r: [f64; 3],
    pub ds: f64,
    /// m; bilinmiyorsa −1
    pub accuracy: f64,
}

#[derive(Debug)]
pub struct Def {
    pub epsg: i32,
    pub name: String,
    pub method: String,
    pub a: f64,
    pub rf: f64,
    /// (EPSG parametre kodu, değer): derece ya da metre
    pub params: Vec<(i32, f64)>,
    pub helmert: Option<Helmert>,
    /// geçerlilik alanı (derece): güney, kuzey, batı, doğu
    pub bounds: [f64; 4],
    pub area: String,
    pub datum: String,
    projection: OnceLock<Projection>,
}

/// Bütün sistemler; ilk kullanımda açılır.
pub fn library() -> &'static [Def] {
    static ALL: OnceLock<Vec<Def>> = OnceLock::new();
    ALL.get_or_init(|| parse(DATA).unwrap_or_default())
}

pub fn by_epsg(epsg: i32) -> Option<&'static Def> {
    static INDEX: OnceLock<HashMap<i32, usize>> = OnceLock::new();
    let all = library();
    INDEX.get_or_init(|| all.iter().enumerate().map(|(k, d)| (d.epsg, k)).collect()).get(&epsg).map(|k| &all[*k])
}

/// Dosya bozuksa `None`.
pub fn parse(bin: &[u8]) -> Option<Vec<Def>> {
    let raw = miniz_oxide::inflate::decompress_to_vec_zlib(bin.strip_prefix(b"CRS1")?).ok()?;
    std::str::from_utf8(&raw).ok()?.split('\n').filter(|l| l.split('|').count() >= 10).map(parse_line).collect()
}

fn parse_line(line: &str) -> Option<Def> {
    let f: Vec<&str> = line.split('|').collect();
    let num = |s: &str| s.parse::<f64>().ok();
    let list = |s: &str| s.split(',').map(num).collect::<Option<Vec<f64>>>();
    let params = f[5].split(';').filter_map(|kv| kv.split_once('=')).map(|(k, v)| Some((k.parse().ok()?, num(v)?)));
    let helmert = match f[6].split_once(',') {
        None => None,
        Some((kind, rest)) => {
            let v = list(rest)?;
            let [tx, ty, tz, rx, ry, rz, ds, ..] = v[..] else { return None };
            Some(Helmert { frame: kind == "CF", t: [tx, ty, tz], r: [rx, ry, rz], ds, accuracy: v.get(7).copied().unwrap_or(-1.0) })
        }
    };
    let d = Def {
        epsg: f[0].parse().ok()?,
        name: f[1].to_owned(),
        method: f[2].to_owned(),
        a: num(f[3])?,
        rf: num(f[4])?,
        params: params.collect::<Option<_>>()?,
        helmert,
        bounds: list(f[7])?.try_into().ok()?,
        area: f[8].to_owned(),
        datum: f[9].to_owned(),
        projection: OnceLock::new(),
    };
    Some(d)
}

impl Def {
    pub fn param(&self, code: i32) -> Option<f64> {
        self.params.iter().find(|p| p.0 == code).map(|p| p.1)
    }
    fn projection(&self) -> &Projection {
        self.projection.get_or_init(|| Projection::new(self))
    }
    /// Konum, geçerlilik alanında mı (0,05° payla)?
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        let [south, north, west, east] = self.bounds;
        let (w, e) = (lon >= west - 0.05, lon <= east + 0.05);
        lat >= south - 0.05 && lat <= north + 0.05 && if west <= east { w && e } else { w || e }
    }
    /// Alanın kısa (ülke) adı.
    pub fn country(&self) -> &str {
        const CUTS: [&str; 7] = [" - ", " between", ":", " north of", " south of", " east of", " west of"];
        CUTS.iter().fold(&self.area[..], |s, c| s.split(c).next().unwrap_or(s)).trim()
    }
    /// (enlem, boylam) WGS84 → [doğu, kuzey]
    pub fn forward(&self, lat: f64, lon: f64) -> [f64; 2] {
        self.forward_by(self.helmert.as_ref(), lat, lon)
    }
    /// Kütüphanedekinin yerine verilen datum dönüşümüyle.
    pub fn forward_by(&self, h: Option<&Helmert>, lat: f64, lon: f64) -> [f64; 2] {
        let g = match h.filter(|h| !h.is_null()) {
            None => [lat, lon],
            Some(h) => from_xyz(h.inverse(to_xyz(lat, lon, WGS84)), (self.a, self.rf)),
        };
        self.projection().forward(to_radians(g[0]), to_radians(g[1]))
    }
    /// (doğu, kuzey) → [enlem, boylam] WGS84
    pub fn inverse(&self, e: f64, n: f64) -> [f64; 2] {
        self.inverse_by(self.helmert.as_ref(), e, n)
    }
    pub fn inverse_by(&self, h: Option<&Helmert>, e: f64, n: f64) -> [f64; 2] {
        let [lat, lon] = self.projection().inverse(e, n).map(to_degrees);
        match h.filter(|h| !h.is_null()) {
            None => [lat, lon],
            Some(h) => from_xyz(h.forward(to_xyz(lat, lon, (self.a, self.rf))), WGS84),
        }
    }
    /// (doğu, kuzey) → kendi datumunda enlem, boylam (derece)
    pub(crate) fn local(&self, e: f64, n: f64) -> [f64; 2] {
        self.projection().inverse(e, n).map(to_degrees)
    }
}

impl Helmert {
    /// Bütün parametreleri sıfır: dönüşüm uygulanmaz.
    pub fn is_null(&self) -> bool {
        self.t == [0.0; 3] && self.r == [0.0; 3] && self.ds == 0.0
    }
    fn rotation(&self) -> ([f64; 3], f64) {
        let s = std::f64::consts::PI / 648000.0;
        (self.r.map(|r| if self.frame { -(r * s) } else { r * s }), 1.0 + self.ds * 1e-6)
    }
    /// Yerel datum → WGS84.
    pub fn forward(&self, x: [f64; 3]) -> [f64; 3] {
        let ([rx, ry, rz], m) = self.rotation();
        [
            self.t[0] + m * (x[0] - rz * x[1] + ry * x[2]),
            self.t[1] + m * (rz * x[0] + x[1] - rx * x[2]),
            self.t[2] + m * (-ry * x[0] + rx * x[1] + x[2]),
        ]
    }
    /// WGS84 → yerel datum (dönüklük matrisinin devriğiyle).
    pub fn inverse(&self, x: [f64; 3]) -> [f64; 3] {
        let ([rx, ry, rz], m) = self.rotation();
        let [u, v, w] = [0, 1, 2].map(|k| (x[k] - self.t[k]) / m);
        [u + rz * v - ry * w, -rz * u + v + rx * w, ry * u - rx * v + w]
    }
}

/// Jeodezik (derece, yükseklik 0) → yer merkezli dik koordinat. `ell`: (a, 1/f).
pub fn to_xyz(lat: f64, lon: f64, ell: (f64, f64)) -> [f64; 3] {
    let e2 = Ellipsoid::new(ell.0, ell.1).e2;
    let (la, lo) = (to_radians(lat), to_radians(lon));
    let n = ell.0 / (1.0 - e2 * sin(la) * sin(la)).sqrt();
    [n * cos(la) * cos(lo), n * cos(la) * sin(lo), n * (1.0 - e2) * sin(la)]
}

/// Yer merkezli dik koordinat → [enlem, boylam] (derece).
pub fn from_xyz(x: [f64; 3], ell: (f64, f64)) -> [f64; 2] {
    let e2 = Ellipsoid::new(ell.0, ell.1).e2;
    let p = hypot(x[0], x[1]);
    let lon = atan2(x[1], x[0]);
    let mut lat = atan2(x[2], p * (1.0 - e2));
    for _ in 0..6 {
        let n = ell.0 / (1.0 - e2 * sin(lat) * sin(lat)).sqrt();
        let h = p / cos(lat) - n;
        lat = atan2(x[2], p * (1.0 - e2 * n / (n + h)));
    }
    [to_degrees(lat), to_degrees(lon)]
}
