//! LandXML (Civil 3D, Plateia, Trimble… ortak biçimi): yüzey, nokta, güzergâh (en kesit ve deveriyle), parsel ve boru ağı okuma ([`read`]), çizime çevirme
//! ([`LandXml::document`]), güzergâhı yol ayarına çevirme ([`LandXml::routes`]), yazma ([`write`]).
//!
//! Yüzey ve nokta okumasının, yüzey yazmasının şartnamesi `kaynak/kotlin/LandXml.kt`'dir. Dosyada nokta "kuzey doğu kot"
//! sırasındadır; burada bütün noktalar [doğu, kuzey, kot] ve bütün boylar metredir. Kotu olmayan noktanın kotu NaN'dır.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

mod document;
mod read;
mod route;
pub mod write;

pub use read::read;
pub use route::{Obstacle, Remark, Route};

pub type P3 = [f64; 3];

#[derive(Debug)]
pub enum Error {
    /// `LandXML` kökü yok
    NotLandXml,
    /// XML yazımı bozuk; dosyadaki yeri (bayt) ve nedeni
    Corrupt(u64, String),
    /// dosya bitmeden kesilmiş
    Truncated,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotLandXml => f.write_str("LandXML dosyası değil"),
            Error::Corrupt(at, why) => write!(f, "LandXML {at}. baytta bozuk: {why}"),
            Error::Truncated => f.write_str("LandXML dosyası yarım"),
        }
    }
}
impl std::error::Error for Error {}

/// Dosyanın başında `LandXML` kökü var mı (UTF-16 da olabilir).
pub fn is_landxml(bytes: &[u8]) -> bool {
    let head: Vec<u8> = bytes.iter().take(8192).filter(|b| **b != 0).map(u8::to_ascii_lowercase).collect();
    // ad alanı öneki de olabilir: <lx:LandXML
    memchr::memmem::find_iter(&head, "landxml").any(|i| {
        let name = head[..i].iter().rposition(|b| !(b.is_ascii_alphanumeric() || b":_-.".contains(b)));
        name.is_some_and(|k| head[k] == b'<') && head.get(i + 7).is_none_or(|b| !b.is_ascii_alphanumeric())
    })
}

/// Dosya adı LandXML uzantılı mı.
pub fn is_path(path: &std::path::Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml") || e.eq_ignore_ascii_case("landxml"))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LandXml {
    pub surfaces: Vec<Surface>,
    pub points: Vec<Point>,
    pub alignments: Vec<Alignment>,
    pub shapes: Vec<Shape>,
    pub networks: Vec<Network>,
    /// dosyadaki uzunluk birimi ve metre karşılığı
    pub unit: (String, f64),
    /// okunmayan bölümler ve sayıları
    pub skipped: std::collections::BTreeMap<String, usize>,
    /// koordinatı olmayan geometri elemanı
    pub without_place: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Surface {
    pub name: String,
    pub points: Vec<P3>,
    /// üçgende son iki köşe aynı; dosyadaki dönüş yönüyle
    pub faces: Vec<[u32; 4]>,
    /// noktası bulunamayan yüz
    pub missing: usize,
    pub breaklines: Vec<Vec<P3>>,
    pub boundaries: Vec<Vec<P3>>,
    /// yüzü olmayan yüzeyin ölçü noktaları
    pub source: Vec<P3>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub name: String,
    pub code: String,
    pub p: P3,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    Line([P3; 2]),
    Curve {
        a: P3,
        b: P3,
        c: P3,
        /// dosyada yazan yarıçap
        r: Option<f64>,
        /// yön (sola mı); yazmıyorsa kısa yay
        left: Option<bool>,
    },
    Spiral {
        a: P3,
        b: P3,
        /// teğetlerin kesişimi
        pi: P3,
        length: f64,
        /// baştaki ve sondaki yarıçap; aliymanda sonsuz
        r: [f64; 2],
        left: bool,
        /// klotoid değilse türü
        other: Option<String>,
    },
    Path(Vec<P3>),
}
impl Element {
    pub fn ends(&self) -> [P3; 2] {
        match self {
            Element::Line(p) => *p,
            Element::Curve { a, b, .. } | Element::Spiral { a, b, .. } => [*a, *b],
            Element::Path(p) => [p[0], p[p.len() - 1]],
        }
    }
}

/// Düşey some noktası; `l` önündeki ve ardındaki kurp boyu.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vertex {
    pub s: f64,
    pub z: f64,
    pub l: [f64; 2],
    /// dairesel düşey kurpun yarıçapı
    pub r: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub name: String,
    pub vertices: Vec<Vertex>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alignment {
    pub name: String,
    pub start: f64,
    pub elements: Vec<Element>,
    pub profiles: Vec<Profile>,
    pub equations: Vec<StationEquation>,
    pub sections: Vec<Section>,
    pub banking: Vec<Banking>,
}

/// En kesitteki bir yüzey.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    /// eşitliksiz istasyon
    pub s: f64,
    pub name: String,
    pub design: bool,
    /// noktalar (eksenden uzaklık, sağ artı; kot), boşluklarda bölünmüş. Kot kimi programda kırmızı çizgiden ölçülür
    /// ([`LandXml::document`] ayırt eder)
    pub lines: Vec<Vec<[f64; 2]>>,
}

/// Bir kurbun tam deveri (%, işaretsiz): başladığı ve (yazılıysa) bittiği istasyon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Banking {
    pub from: f64,
    pub to: Option<f64>,
    pub e: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Network {
    pub name: String,
    pub structures: Vec<Structure>,
    pub pipes: Vec<Pipe>,
}

/// Baca, ızgara ya da bağlantı.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Structure {
    pub name: String,
    /// yeri; kotu kapak kotudur, yazılmamışsa NaN
    pub p: Option<P3>,
    pub sump: Option<f64>,
    /// borunun adı ve bacadaki akar kotu
    pub inverts: Vec<(String, f64)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pipe {
    pub name: String,
    /// iki ucundaki bacanın adı
    pub ends: [String; 2],
    pub size: Size,
    /// yay borunun geçtiği ara nokta
    pub through: Option<P3>,
}

/// Borunun iç ölçüsü, m.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Size {
    #[default]
    Unknown,
    /// çapın birimi yazılmamış; dosyadaki sayı
    Raw(f64),
    Circle(f64),
    /// genişlik, yükseklik
    Box(f64, f64),
}
/// İstasyon eşitliği; `at` eşitliksiz istasyondur (`staInternal`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StationEquation {
    pub at: f64,
    pub back: Option<f64>,
    pub ahead: f64,
    /// bundan sonra istasyonlar azalır
    pub decreasing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Parcel,
    Feature,
}

/// Parsel ya da çizgi (Civil 3D "feature line").
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub kind: ShapeKind,
    pub name: String,
    /// çizgide kaynağın katmanı
    pub layer: Option<String>,
    pub center: Option<P3>,
    pub elements: Vec<Element>,
}
