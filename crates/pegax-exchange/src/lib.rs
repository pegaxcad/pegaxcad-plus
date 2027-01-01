//! Alışveriş biçimleri. Hepsi aynı ara türe ([`Feature`]) okunur ve ondan yazılır; çizimle bağı `pegax_project::exchange`,
//! dosya açma `pegax_io`'dadır. Koordinat dosyadaki gibidir: coğrafi biçimlerde [boylam, enlem], ötekilerde
//! [sağa, yukarı].
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod geojson;
pub mod kml;
pub mod nmea;
pub mod shp;
pub mod xlsx;
mod xml;
pub mod zip;

/// x, y, kot; kotu olmayan noktada NaN.
pub type P3 = [f64; 3];

#[derive(Clone, Debug, PartialEq)]
pub enum Geometry {
    Point(P3),
    Line(Vec<P3>),
    /// önce dış halka; halkanın son noktası ilkinin tekrarı değildir
    Area(Vec<Vec<P3>>),
}
impl Geometry {
    pub fn points(&self) -> impl Iterator<Item = &P3> {
        let (one, line, rings): (&[P3], &[P3], &[Vec<P3>]) = match self {
            Geometry::Point(p) => (std::slice::from_ref(p), &[], &[]),
            Geometry::Line(l) => (&[], l, &[]),
            Geometry::Area(r) => (&[], &[], r),
        };
        one.iter().chain(line).chain(rings.iter().flatten())
    }
    pub fn map(self, f: &mut impl FnMut(P3) -> P3) -> Geometry {
        match self {
            Geometry::Point(p) => Geometry::Point(f(p)),
            Geometry::Line(l) => Geometry::Line(l.into_iter().map(&mut *f).collect()),
            Geometry::Area(r) => Geometry::Area(r.into_iter().map(|l| l.into_iter().map(&mut *f).collect()).collect()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Feature {
    pub layer: String,
    pub name: String,
    pub data: Vec<(String, String)>,
    /// 0xRRGGBB
    pub color: Option<u32>,
    pub fill: Option<u32>,
    pub geometry: Geometry,
}
impl Feature {
    pub fn new(layer: impl Into<String>, name: impl Into<String>, geometry: Geometry) -> Feature {
        Feature { layer: layer.into(), name: name.into(), data: vec![], color: None, fill: None, geometry }
    }
}

/// Dosyadaki nesneler.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Collection {
    pub features: Vec<Feature>,
    /// koordinatların sistemi biliniyorsa; coğrafi ise 4326
    pub epsg: Option<i32>,
    /// okunamayan nesne sayısı
    pub skipped: usize,
}

/// WGS84 enlem ve boylam.
pub const GEOGRAPHIC: i32 = 4326;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// sıkıştırılmış dosya bozuk ya da eksik
    Archive,
    /// içeriği çözülemedi
    Broken,
    /// okunacak nesne yok
    Empty,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::Archive => "sıkıştırılmış dosya bozuk",
            Error::Broken => "dosya bozuk ya da yarım",
            Error::Empty => "dosyada okunacak nesne yok",
        })
    }
}
impl std::error::Error for Error {}

/// Biçimi içeriğinden tanır; bu kasanın okumadığı dosyada `None`.
pub fn read(bytes: &[u8]) -> Option<Result<Collection, Error>> {
    if zip::is_zip(bytes) {
        let has = |end: &str| zip::names(bytes).is_ok_and(|n| n.iter().any(|n| n.to_lowercase().ends_with(end)));
        return if has(".kml") {
            Some(kml::read(bytes))
        } else if has(".shp") {
            Some(shp::read_zip(bytes))
        } else {
            None
        };
    }
    if shp::is_shp(bytes) {
        return Some(shp::read(bytes, &shp::Parts::default()));
    }
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(2048)]).to_lowercase();
    if head.contains("<kml") {
        return Some(kml::read(bytes));
    }
    if head.trim_start_matches('\u{feff}').trim_start().starts_with('{') && geojson::is_geojson(bytes) {
        return Some(geojson::read(bytes));
    }
    nmea::is_nmea(bytes).then(|| nmea::collection(bytes))
}

/// Halkanın kapanış tekrarı atılır.
pub(crate) fn open_ring(mut r: Vec<P3>) -> Vec<P3> {
    while r.len() > 1 && r[0][..2] == r[r.len() - 1][..2] {
        r.pop();
    }
    r
}
/// İşaretli alan (artı: saat yönünün tersi).
pub(crate) fn ring_area(r: &[P3]) -> f64 {
    let o = r.first().copied().unwrap_or_default();
    let cross = |(a, b): (&P3, &P3)| (a[0] - o[0]) * (b[1] - o[1]) - (b[0] - o[0]) * (a[1] - o[1]);
    r.iter().zip(r.iter().cycle().skip(1)).map(cross).sum::<f64>() / 2.0
}
