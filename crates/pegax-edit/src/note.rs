//! Ölçü, işaret çizgisi, tablo ve akıllı sembol. Çizimde adsız bir bloğun (`*N…`) yerleşimidir: her program aynı görür, seçme,
//! taşıma ve kaydetme öteki bloklarla aynıdır. Nereden türediği burada durur; kaynağı değişince içerik yeniden üretilir ([`crate::tie`]).

use crate::prims::{dist, lerp, P2, P3};
use crate::request::text;
use pegax_geom::math::{atan2, cos, hypot, sin, to_degrees, to_radians};
use pegax_geom::Affine;
use pegax_model::{Entity, Kind, TextStyle};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Noktanın kaynak nesnedeki yeri.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum At {
    Vertex(usize),
    /// kenarın ortası
    Mid(usize),
    Center,
    /// daire ya da yay üzerinde, derece
    Angle(f64),
    /// yol boyunca: kenar + pay
    On(f64),
    /// nokta, yazı ya da bloğun yeri
    Insert,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tie {
    pub source: u32,
    pub at: At,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sign {
    /// kot
    Level,
    /// iki nokta arasındaki eğim, yokuş aşağı
    Slope,
    /// nirengi: ad ve koordinatlar
    Control,
}
/// Tablonun canlı verisi. Boşsa hücreler elle yazılmıştır.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "of", rename_all = "camelCase")]
pub enum Data {
    /// noktaların adı ve koordinatları
    Points,
    /// kapalı çizginin köşeleri, kenarları ve alanı
    Corners,
    /// blok yerleşimlerinin öznitelikleri
    Attributes,
    /// dışarıdan gelen tablo ([`Outside::tables`])
    Named { name: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Shape {
    /// iki nokta ve ölçü çizgisinin geçtiği yer; `angle` doğrultu (0 yatay, 90 dikey)
    Linear {
        angle: f64,
    },
    Aligned,
    /// iki doğru (dört nokta) ve yayın geçtiği yer
    Angle,
    /// merkez, saat yönünün tersine başı ve sonu, yer
    ArcLength,
    /// merkez, çevrede bir nokta, yer
    Radius,
    Diameter,
    /// nokta ve yazının yeri; `x`: sağa değer, yoksa yukarı
    Ordinate {
        x: bool,
    },
    /// yazının yeri ve okların uçları; `block`: yazı yerine blok
    Leader {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        block: Option<String>,
    },
    /// sol üst köşe
    Table {
        widths: Vec<f64>,
        cells: Vec<Vec<String>>,
        angle: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        data: Option<Data>,
    },
    /// yeri (eğimde iki nokta)
    Symbol {
        sign: Sign,
        angle: f64,
    },
    /// kullanıcının bloğu nesneye bağlıdır; `d`: bağlandığı noktadan uzaklığı
    Pin {
        d: P2,
    },
    /// alanlı yazı: `{TARIH}`; nesne yazının kendisidir
    Field {
        form: String,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    pub shape: Shape,
    pub points: Vec<P2>,
    /// `points`'in kotları; bilinmeyen yok
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<Option<f64>>,
    /// `points`'in bağları
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ties: Vec<Option<Tie>>,
    /// tablonun kaynakları
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<u32>,
    /// ölçü stili
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub style: String,
    /// ölçünün üstüne yazılan (`<>` ölçülen değer), işaret çizgisinin yazısı
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// tablo ve sembolün yazı yüksekliği, m
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// bağlandığı nesne silindi
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub broken: bool,
}
impl Note {
    pub fn new(shape: Shape, points: Vec<P2>) -> Note {
        let n = points.len();
        Note {
            shape,
            points,
            levels: vec![],
            ties: vec![None; n],
            uses: vec![],
            style: String::new(),
            text: None,
            height: None,
            broken: false,
        }
    }
    pub fn sources(&self) -> impl Iterator<Item = u32> + '_ {
        self.ties.iter().flatten().map(|t| t.source).chain(self.uses.iter().copied())
    }
    /// İçeriği üretilen blok; ötekiler kullanıcının nesnesidir.
    pub fn owns_block(&self) -> bool {
        !matches!(self.shape, Shape::Pin { .. } | Shape::Field { .. })
    }
    pub fn is_dimension(&self) -> bool {
        use Shape::*;
        matches!(self.shape, Linear { .. } | Aligned | Angle | ArcLength | Radius | Diameter | Ordinate { .. })
    }
    /// Verilen sayıda noktası var ve bütün değerleri çizilebilir.
    pub fn is_valid(&self) -> bool {
        let n = self.points.len();
        let count = match &self.shape {
            Shape::Linear { .. } | Shape::Aligned | Shape::Radius | Shape::Diameter => n == 3,
            Shape::Angle => n == 5,
            Shape::ArcLength => n == 4,
            Shape::Ordinate { .. } => n == 2,
            Shape::Leader { .. } => (2..=64).contains(&n),
            Shape::Symbol { sign: Sign::Slope, .. } => n == 2,
            Shape::Field { .. } => n <= 1,
            _ => n == 1,
        };
        let sane = match &self.shape {
            Shape::Table { widths, cells, .. } => {
                (1..=60).contains(&widths.len())
                    && widths.iter().all(|w| w.is_finite() && *w > 0.0)
                    && cells.len() <= 5000
                    && cells.iter().flatten().all(|c| c.chars().count() <= 500)
            }
            Shape::Field { form } => form.chars().count() <= 5000,
            _ => true,
        };
        let height = self.height.is_none_or(|h| h.is_finite() && h > 0.0);
        count && sane && height && self.points.as_flattened().iter().all(|v| v.is_finite() && v.abs() < 1e12)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tip {
    #[default]
    Arrow,
    Open,
    Tick,
    Dot,
    None,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AngleUnit {
    #[default]
    Grad,
    Deg,
    Dms,
}

/// Ölçü stili (DIMSTYLE). Boylar kâğıtta mm'dir, `scale` (1:N) ile çizime geçer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DimStyle {
    pub name: String,
    pub scale: f64,
    pub tip: Tip,
    pub tip_size: f64,
    pub height: f64,
    /// yazı ile çizgi arası
    pub gap: f64,
    /// uzatma çizgisinin ölçü çizgisini aşması ve nesneden uzaklığı
    pub beyond: f64,
    pub offset: f64,
    pub digits: usize,
    pub angle_digits: usize,
    /// "m", "cm", "mm", "km"
    pub unit: String,
    /// birim yazılır
    pub suffix: bool,
    pub angle_unit: AngleUnit,
    /// artı ve eksi sapma, çizim birimi (m)
    pub tolerance: Option<[f64; 2]>,
    /// yazı hep yatay
    pub flat: bool,
    /// arazide: ölçek katsayısı ve kot indirgemesi geri alınır
    pub ground: bool,
    pub comma: bool,
    /// ACI; 0 nesnenin rengi
    pub color: i32,
    pub text_color: i32,
    pub text_style: Option<String>,
}
impl Default for DimStyle {
    fn default() -> Self {
        DimStyle {
            name: String::new(),
            scale: 1000.0,
            tip: Tip::Arrow,
            tip_size: 2.5,
            height: 2.5,
            gap: 0.8,
            beyond: 1.25,
            offset: 0.6,
            digits: 2,
            angle_digits: 4,
            unit: "m".into(),
            suffix: false,
            angle_unit: AngleUnit::Grad,
            tolerance: None,
            flat: false,
            ground: false,
            comma: false,
            color: 0,
            text_color: 0,
            text_style: None,
        }
    }
}
impl DimStyle {
    pub fn is_valid(&self) -> bool {
        let size = |v: f64| v.is_finite() && (0.0..=1000.0).contains(&v);
        let name = self.name.trim();
        !name.is_empty()
            && name.chars().count() <= 60
            && self.scale.is_finite()
            && (1e-3..=1e7).contains(&self.scale)
            && self.height > 0.0
            && [self.tip_size, self.height, self.gap, self.beyond, self.offset].into_iter().all(size)
            && self.digits <= 8
            && self.angle_digits <= 8
            && (0..=255).contains(&self.color)
            && (0..=255).contains(&self.text_color)
            && self.tolerance.is_none_or(|t| t.iter().all(|v| v.is_finite() && *v >= 0.0))
            && ["m", "cm", "mm", "km"].contains(&&self.unit[..])
    }
    /// Kâğıttaki mm'nin çizimdeki boyu.
    pub fn mm(&self, v: f64) -> f64 {
        v * self.scale / 1000.0
    }
    fn number(&self, v: f64, digits: usize) -> String {
        let s = format!("{v:.digits$}");
        // −0.00
        let s = if s.starts_with('-') && !s.contains(|c: char| ('1'..='9').contains(&c)) { s[1..].to_owned() } else { s };
        if self.comma {
            s.replace('.', ",")
        } else {
            s
        }
    }
    pub fn length(&self, v: f64) -> String {
        let k = match &self.unit[..] {
            "cm" => 100.0,
            "mm" => 1000.0,
            "km" => 1e-3,
            _ => 1.0,
        };
        let mut s = self.number(v * k, self.digits);
        match self.tolerance {
            Some([a, b]) if a == b => s += &format!(" ±{}", self.number(a * k, self.digits)),
            Some([a, b]) => s += &format!(" +{}/-{}", self.number(a * k, self.digits), self.number(b * k, self.digits)),
            None => {}
        }
        if self.suffix {
            s += &format!(" {}", self.unit);
        }
        s
    }
    pub fn angle(&self, deg: f64) -> String {
        match self.angle_unit {
            AngleUnit::Grad => self.number(deg / 0.9, self.angle_digits) + "ᵍ",
            AngleUnit::Deg => self.number(deg, self.angle_digits) + "°",
            AngleUnit::Dms => {
                let digits = self.angle_digits.saturating_sub(4);
                let unit = 10f64.powi(digits as i32);
                let all = (deg * 3600.0 * unit).round() as u64;
                let (whole, part) = (all / unit as u64, all % unit as u64);
                let second = if digits > 0 { format!("{:02}.{part:0digits$}", whole % 60) } else { format!("{:02}", whole % 60) };
                format!("{}°{:02}'{}\"", whole / 3600, whole / 60 % 60, if self.comma { second.replace('.', ",") } else { second })
            }
        }
    }
}

/// Otomatik etiketin gösterdiği.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Target {
    /// kapalı çizgi
    Area,
    /// her kenar
    Edges,
    Point,
    /// çizginin bütünü (boru): ortasına
    Line,
}
/// Etiket stili.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct LabelStyle {
    pub name: String,
    pub target: Target,
    /// `{ad} {kot:2}`
    pub form: String,
    /// kalıpta ondalık yazılmamışsa
    pub digits: usize,
    pub height: f64,
    /// boşsa kaynağın katmanı
    pub layer: String,
    pub text_style: Option<String>,
    /// noktadan uzaklığı, yazı yüksekliğinin katı
    pub d: P2,
}
impl Default for LabelStyle {
    fn default() -> Self {
        let form = "{ad} {kot}".into();
        LabelStyle {
            name: String::new(),
            target: Target::Point,
            form,
            digits: 2,
            height: 2.0,
            layer: String::new(),
            text_style: None,
            d: [0.6, 0.4],
        }
    }
}
impl LabelStyle {
    pub fn is_valid(&self) -> bool {
        let form = self.form.trim();
        !self.name.trim().is_empty()
            && self.name.chars().count() <= 60
            && !form.is_empty()
            && form.chars().count() <= 200
            && !form.chars().any(char::is_control)
            && self.digits <= 8
            && self.height.is_finite()
            && self.height > 0.0
            && self.d.iter().all(|v| v.is_finite())
    }
}
/// Yeni çizilen nesne kendiliğinden etiketlenir.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Auto {
    /// etiket stili
    pub style: String,
    /// yalnız bu katmanda; boşsa hepsinde
    #[serde(default)]
    pub layer: String,
}
/// Çizimin biçem tabloları; değişimi geri alınır, projede saklanır.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tables {
    pub texts: Vec<TextStyle>,
    pub dims: Vec<DimStyle>,
    pub labels: Vec<LabelStyle>,
    pub auto: Vec<Auto>,
    /// çizimin ölçeği, 1:N: kâğıtta mm verilen boylar çizime bununla geçer
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
}

type Level = Arc<dyn Fn(P2) -> Option<f64> + Send + Sync>;
type Ground = Arc<dyn Fn(P2, P2, Option<f64>) -> Option<f64> + Send + Sync>;
type Measure = Arc<dyn Fn(&str, &[P2]) -> Option<f64> + Send + Sync>;
/// Çizimin dışından gelen değerler.
#[derive(Clone, Default)]
pub struct Outside {
    /// `{TARIH}`, `{PROJE_ADI}`…; adlar [`crate::fold`] ile sadeleşmiş
    pub fields: BTreeMap<String, String>,
    /// arazi yüzeyinin kotu
    pub level: Option<Level>,
    /// arazi uzunluğu / projeksiyon uzunluğu: iki uç ve ortalama kot
    pub ground: Option<Ground>,
    /// çizginin hesaptan gelen değeri: "cap", "egim"
    pub measure: Option<Measure>,
    pub tables: BTreeMap<String, Vec<Vec<String>>>,
}

/// Yazının genişliği, yaklaşık (kutu [`crate::prims`]'inkiyle aynı orandadır).
pub(crate) fn width(s: &str, h: f64) -> f64 {
    s.chars().count() as f64 * h * 0.75
}
fn unit(a: P2, b: P2) -> P2 {
    let l = dist(a, b);
    if l > 0.0 {
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    } else {
        [1.0, 0.0]
    }
}
fn along(p: P2, d: P2, k: f64) -> P2 {
    [p[0] + d[0] * k, p[1] + d[1] * k]
}
fn angle_of(d: P2) -> f64 {
    to_degrees(atan2(d[1], d[0])).rem_euclid(360.0)
}
fn toward(deg: f64) -> P2 {
    [cos(to_radians(deg)), sin(to_radians(deg))]
}
/// Baş aşağı durmayan yazı açısı.
fn upright(deg: f64) -> f64 {
    let a = deg.rem_euclid(360.0);
    if a > 90.0 + 1e-6 && a <= 270.0 + 1e-6 {
        a - 180.0
    } else if a > 270.0 {
        a - 360.0
    } else {
        a
    }
}

/// Bloğun içeriği.
pub(crate) struct Pen<'a> {
    pub out: Vec<Entity>,
    s: &'a DimStyle,
}
impl Pen<'_> {
    fn put(&mut self, mut e: Entity, color: i32) {
        // renk ve katman yerleşimden gelir
        e.color = color;
        self.out.push(e);
    }
    fn line(&mut self, a: P2, b: P2) {
        if dist(a, b) > 1e-9 {
            self.put(Entity::new(Kind::Line, vec![a[0], a[1], 0.0, b[0], b[1], 0.0], vec![]), self.s.color);
        }
    }
    fn arc(&mut self, c: P2, r: f64, from: f64, to: f64) {
        self.put(Entity::new(Kind::Arc, vec![c[0], c[1], 0.0, r, from.rem_euclid(360.0), to.rem_euclid(360.0)], vec![]), self.s.color);
    }
    fn solid(&mut self, p: [P2; 3]) {
        let f = [p[0], p[1], p[2], p[2]].iter().flat_map(|p| [p[0], p[1], 0.0]).collect();
        self.put(Entity::new(Kind::Solid, f, vec![]), self.s.color);
    }
    /// Ucu `p`'de, `d` yönünden gelen ok.
    fn tip(&mut self, p: P2, d: P2) {
        let size = self.s.mm(self.s.tip_size);
        let (n, back) = ([-d[1], d[0]], along(p, d, -size));
        match self.s.tip {
            Tip::Arrow => self.solid([p, along(back, n, size / 6.0), along(back, n, -size / 6.0)]),
            Tip::Open => {
                self.line(along(back, n, size / 3.0), p);
                self.line(along(back, n, -size / 3.0), p);
            }
            Tip::Tick => {
                let q = [(d[0] + n[0]) * size / 3.0, (d[1] + n[1]) * size / 3.0];
                self.line([p[0] - q[0], p[1] - q[1]], [p[0] + q[0], p[1] + q[1]]);
            }
            Tip::Dot => {
                let mut f = vec![0.0];
                for x in [-1.0, 1.0] {
                    f.extend([p[0] + x * size / 8.0, p[1], 1.0]);
                }
                let mut e = Entity::new(Kind::LwPolyline, f, vec![1]);
                e.width = size / 4.0;
                self.put(e, self.s.color);
            }
            Tip::None => {}
        }
    }
    fn text(&mut self, p: P2, h: f64, rot: f64, s: &str, align: [i32; 2]) {
        let mut e = text([p[0], p[1], 0.0], h, rot, s, align);
        e.style.clone_from(&self.s.text_style);
        self.put(e, self.s.text_color);
    }
    /// Ölçü çizgisi, uçlarındaki oklar ve üstündeki yazı.
    fn measure(&mut self, a: P2, b: P2, label: &str) {
        let d = unit(a, b);
        let (l, size) = (dist(a, b), self.s.mm(self.s.tip_size));
        self.line(a, b);
        if l < 2.5 * size && self.s.tip != Tip::Tick {
            // sığmayan oklar dışarıdan gösterir
            for (p, k) in [(a, 1.0), (b, -1.0)] {
                self.tip(p, [d[0] * k, d[1] * k]);
                self.line(along(p, d, -k * 2.0 * size), p);
            }
        } else {
            self.tip(a, [-d[0], -d[1]]);
            self.tip(b, d);
        }
        let rot = if self.s.flat { 0.0 } else { upright(angle_of(d)) };
        let up = toward(rot + 90.0);
        self.text(along(lerp(a, b, 0.5), up, self.s.mm(self.s.gap)), self.s.mm(self.s.height), rot, label, [1, 0]);
    }
    /// Nesneden ölçü çizgisine uzatma.
    fn extension(&mut self, from: P2, to: P2) {
        if dist(from, to) > self.s.mm(self.s.offset) {
            let d = unit(from, to);
            self.line(along(from, d, self.s.mm(self.s.offset)), along(to, d, self.s.mm(self.s.beyond)));
        }
    }
}

/// İki doğrunun kesişimi.
fn cross(a: P2, b: P2, c: P2, d: P2) -> Option<P2> {
    let (u, v) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]]);
    let k = u[0] * v[1] - u[1] * v[0];
    let size = hypot(u[0], u[1]) * hypot(v[0], v[1]);
    (k.abs() > 1e-9 * size && size > 0.0).then(|| along(a, u, ((c[0] - a[0]) * v[1] - (c[1] - a[1]) * v[0]) / k))
}

/// Açı ölçüsünün köşesi ve saat yönünün tersine iki doğrultusu, derece.
pub(crate) fn corner(p: &[P2]) -> Option<(P2, f64, f64)> {
    let same = dist(p[0], p[2]) < 1e-9;
    let v = if same { p[0] } else { cross(p[0], p[1], p[2], p[3])? };
    // doğrunun uzak ucu: köşeye değen uç yön vermez
    let ray = |a: P2, b: P2| angle_of(unit(v, if dist(v, a) > dist(v, b) { a } else { b }));
    let (a, b) = (ray(p[0], p[1]), ray(p[2], p[3]));
    let place = angle_of(unit(v, p[4]));
    let inside = |from: f64, to: f64| (place - from).rem_euclid(360.0) <= (to - from).rem_euclid(360.0);
    if same {
        return Some(if inside(a, b) { (v, a, b) } else { (v, b, a) });
    }
    // dört açıdan içine tıklanan
    let mut rays = [a, b, a + 180.0, b + 180.0].map(|r| r.rem_euclid(360.0));
    rays.sort_by(f64::total_cmp);
    (0..4).map(|k| (rays[k], rays[(k + 1) % 4])).find(|(x, y)| inside(*x, *y)).map(|(x, y)| (v, x, y))
}

/// Ölçülen değer: uzunluk (m) ya da açı (derece). `ground`: arazi uzunluğuna çevirir.
pub fn value(n: &Note, s: &DimStyle, out: &Outside) -> Option<f64> {
    let p = &n.points;
    let level = {
        let known: Vec<f64> = n.levels.iter().take(2).flatten().copied().collect();
        (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
    };
    let real = |v: f64, a: P2, b: P2| match (&out.ground, s.ground) {
        (Some(g), true) => g(a, b, level).map_or(v, |k| v * k),
        _ => v,
    };
    Some(match n.shape {
        Shape::Linear { angle } => {
            let d = toward(angle);
            real(((p[1][0] - p[0][0]) * d[0] + (p[1][1] - p[0][1]) * d[1]).abs(), p[0], p[1])
        }
        Shape::Aligned => real(dist(p[0], p[1]), p[0], p[1]),
        Shape::Angle => corner(p).map(|(_, a, b)| (b - a).rem_euclid(360.0))?,
        Shape::ArcLength => {
            let sweep = (angle_of(unit(p[0], p[2])) - angle_of(unit(p[0], p[1]))).rem_euclid(360.0);
            real(dist(p[0], p[1]) * to_radians(sweep), p[1], p[2])
        }
        Shape::Radius => real(dist(p[0], p[1]), p[0], p[1]),
        Shape::Diameter => real(2.0 * dist(p[0], p[1]), p[0], p[1]),
        Shape::Ordinate { x } => p[0][if x { 0 } else { 1 }],
        _ => return None,
    })
}

/// Notun blok içeriği, dünya koordinatında. `blocks`: işaret çizgisinin bloğu var mı.
pub(crate) fn content(n: &Note, s: &DimStyle, out: &Outside, name: Option<&str>) -> Option<Vec<Entity>> {
    let p = &n.points;
    let mut pen = Pen { out: vec![], s };
    let label = |auto: String| match n.text.as_deref().filter(|t| !t.is_empty()) {
        Some(t) => t.replace("<>", &auto),
        None => auto,
    };
    let h = n.height.unwrap_or(s.mm(s.height));
    match &n.shape {
        Shape::Linear { .. } | Shape::Aligned => {
            let d = if let Shape::Linear { angle } = n.shape { toward(angle) } else { unit(p[0], p[1]) };
            let normal = [-d[1], d[0]];
            let foot = |q: P2| along(q, normal, (p[2][0] - q[0]) * normal[0] + (p[2][1] - q[1]) * normal[1]);
            let (a, b) = (foot(p[0]), foot(p[1]));
            pen.extension(p[0], a);
            pen.extension(p[1], b);
            pen.measure(a, b, &label(s.length(value(n, s, out)?)));
        }
        Shape::Angle => {
            let (v, a, b) = corner(p)?;
            let r = dist(v, p[4]).max(1e-6);
            let (from, to) = (along(v, toward(a), r), along(v, toward(b), r));
            for (e, d) in [(from, a), (to, b)] {
                // kenarın kendisi yaya yetişmiyorsa uzatılır
                let far = p[..4].iter().filter(|q| {
                    (angle_of(unit(v, **q)) - d).rem_euclid(360.0).min(360.0 - (angle_of(unit(v, **q)) - d).rem_euclid(360.0)) < 1e-6
                });
                let far = far.map(|q| dist(v, *q)).fold(0.0, f64::max);
                if far < r {
                    pen.extension(along(v, toward(d), far), e);
                }
            }
            pen.arc(v, r, a, b);
            pen.tip(from, toward(a - 90.0));
            pen.tip(to, toward(b + 90.0));
            let m = a + (b - a).rem_euclid(360.0) / 2.0;
            let rot = if s.flat { 0.0 } else { upright(m - 90.0) };
            let up = toward(rot + 90.0);
            // dış yanda; alttaki yazının tabanı değil üstü çizgiye yakındır
            let outward = toward(m);
            let below = up[0] * outward[0] + up[1] * outward[1] < 0.0;
            pen.text(
                along(along(v, outward, r), outward, s.mm(s.gap)),
                h,
                rot,
                &label(s.angle(value(n, s, out)?)),
                [1, if below { 3 } else { 0 }],
            );
        }
        Shape::ArcLength => {
            let (a, b) = (angle_of(unit(p[0], p[1])), angle_of(unit(p[0], p[2])));
            let r = dist(p[0], p[3]).max(1e-6);
            for (q, d) in [(p[1], a), (p[2], b)] {
                pen.extension(q, along(p[0], toward(d), r));
            }
            pen.arc(p[0], r, a, b);
            pen.tip(along(p[0], toward(a), r), toward(a - 90.0));
            pen.tip(along(p[0], toward(b), r), toward(b + 90.0));
            let m = a + (b - a).rem_euclid(360.0) / 2.0;
            let rot = if s.flat { 0.0 } else { upright(m - 90.0) };
            let (up, outward) = (toward(rot + 90.0), toward(m));
            let below = up[0] * outward[0] + up[1] * outward[1] < 0.0;
            let at = along(p[0], outward, r + s.mm(s.gap));
            pen.text(at, h, rot, &label(format!("⌒{}", s.length(value(n, s, out)?))), [1, if below { 3 } else { 0 }]);
        }
        Shape::Radius | Shape::Diameter => {
            let (r, d) = (dist(p[0], p[1]), unit(p[0], p[2]));
            let edge = along(p[0], d, r);
            let whole = n.shape == Shape::Diameter;
            let far = dist(p[0], p[2]);
            if whole {
                let other = along(p[0], d, -r);
                pen.line(other, if far > r { p[2] } else { edge });
                pen.tip(other, [-d[0], -d[1]]);
                pen.tip(edge, d);
            } else {
                // dışarıdaki yazıdan çevreye, içerideki yazıdan yine çevreye
                pen.line(p[2], edge);
                pen.tip(edge, if far > r { [-d[0], -d[1]] } else { d });
            }
            let v = s.length(value(n, s, out)?);
            let rot = if s.flat { 0.0 } else { upright(angle_of(d)) };
            let right = toward(rot);
            let ha = if right[0] * d[0] + right[1] * d[1] >= 0.0 { 0 } else { 2 };
            let at = along(p[2], toward(rot + 90.0), s.mm(s.gap));
            pen.text(at, h, rot, &label(format!("{}{v}", if whole { "Ø" } else { "R" })), [if far > r { ha } else { 2 - ha }, 0]);
        }
        Shape::Ordinate { x } => {
            // sağa değer dikey, yukarı değer yatay çizgiyle gösterilir
            let bend = if *x { [p[0][0], p[1][1]] } else { [p[1][0], p[0][1]] };
            let d = unit(p[0], bend);
            pen.line(along(p[0], d, s.mm(s.offset)), bend);
            let rot = if *x { 90.0 } else { 0.0 };
            let ha = if d[0] + d[1] >= 0.0 { 0 } else { 2 };
            let v = s.length(value(n, s, out)?);
            pen.text(along(bend, d, s.mm(s.gap)), h, rot, &label(v), [ha, 2]);
        }
        Shape::Leader { block } => {
            let mean = p[1..].iter().map(|q| q[0]).sum::<f64>() / (p.len() - 1) as f64;
            let right = mean <= p[0][0];
            let side = if right { 1.0 } else { -1.0 };
            let start = [p[0][0] - side * s.mm(s.tip_size), p[0][1]];
            for q in &p[1..] {
                pen.line(start, *q);
                pen.tip(*q, unit(start, *q));
            }
            let t = n.text.as_deref().unwrap_or("");
            let lines: Vec<&str> = t.split('\n').collect();
            if let Some(b) = block {
                let k = h.max(1e-9);
                let mut e = Entity::new(Kind::Insert, vec![p[0][0] + side * k, p[0][1], 0.0, k, k, k, 0.0, 0.0, 0.0], vec![1, 1]);
                e.s = vec![Some(b.clone())];
                pen.line(start, p[0]);
                pen.put(e, 0);
            } else {
                // yazının altı çizgilidir; çok satırda çizgi ilk satırın altındadır
                let wide = lines.iter().map(|l| width(l, h)).fold(0.0, f64::max);
                pen.line(start, [p[0][0] + side * wide, p[0][1]]);
                for (k, l) in lines.iter().enumerate() {
                    let y = p[0][1] + s.mm(s.gap) - if k == 0 { 0.0 } else { h * 5.0 / 3.0 * k as f64 + s.mm(s.gap) };
                    pen.text([p[0][0], y], h, 0.0, l, [if right { 0 } else { 2 }, 0]);
                }
            }
        }
        Shape::Table { widths, cells, angle, .. } => {
            let t = Affine::translate(p[0][0], p[0][1]).then(&Affine::rotate(*angle));
            let at = |x: f64, y: f64| [t.x(x, y), t.y(x, y)];
            let shown = crate::table::evaluate(cells);
            let row = 2.0 * h;
            let (wide, tall) = (widths.iter().sum::<f64>(), row * cells.len() as f64);
            for k in 0..=cells.len() {
                pen.line(at(0.0, -row * k as f64), at(wide, -row * k as f64));
            }
            let mut x = 0.0;
            for k in 0..=widths.len() {
                pen.line(at(x, 0.0), at(x, -tall));
                x += widths.get(k).copied().unwrap_or(0.0);
            }
            for (r, line) in shown.iter().enumerate() {
                let mut x = 0.0;
                for (w, c) in widths.iter().zip(line) {
                    // başlık ortada, sayı sağda, yazı solda
                    let number = !c.is_empty() && crate::table::number(c).is_some();
                    let ha = if r == 0 {
                        1
                    } else if number {
                        2
                    } else {
                        0
                    };
                    let dx = [h * 0.5, w / 2.0, w - h * 0.5][ha as usize];
                    if !c.is_empty() {
                        pen.text(at(x + dx, -row * (r as f64 + 0.5)), h, *angle, c, [ha, 2]);
                    }
                    x += w;
                }
            }
        }
        Shape::Symbol { sign: Sign::Level, angle } => {
            let z = n.levels.first().copied().flatten()?;
            let (x, y) = (toward(*angle), toward(angle + 90.0));
            let at = |a: f64, b: f64| along(along(p[0], x, a * h), y, b * h);
            pen.solid([at(0.0, 0.0), at(0.6, 1.0), at(-0.6, 1.0)]);
            let s = label(s.number(z, s.digits));
            pen.line(at(-0.6, 1.0), along(at(0.9, 1.0), x, width(&s, h)));
            pen.text(at(0.9, 1.25), h, *angle, &s, [0, 0]);
        }
        Shape::Symbol { sign: Sign::Slope, .. } => {
            let z = [0, 1].map(|k| n.levels.get(k).copied().flatten());
            let (a, b) = (z[0]?, z[1]?);
            let l = dist(p[0], p[1]);
            if l < 1e-9 {
                return None;
            }
            // ok suyun aktığı yeri gösterir
            let (from, to) = if a >= b { (p[0], p[1]) } else { (p[1], p[0]) };
            let d = unit(from, to);
            pen.line(from, to);
            pen.tip(to, d);
            let rot = upright(angle_of(d));
            let v = label(format!("%{}", s.number((a - b).abs() / l * 100.0, s.digits)));
            pen.text(along(lerp(from, to, 0.5), toward(rot + 90.0), s.mm(s.gap)), h, rot, &v, [1, 0]);
        }
        Shape::Symbol { sign: Sign::Control, .. } => {
            let at = |a: f64, b: f64| [p[0][0] + a * h, p[0][1] + b * h];
            let q = [at(-0.9, -0.52), at(0.9, -0.52), at(0.0, 1.04)];
            (0..3).for_each(|k| pen.line(q[k], q[(k + 1) % 3]));
            pen.solid([at(-0.15, -0.1), at(0.15, -0.1), at(0.0, 0.15)]);
            let mut lines: Vec<String> = name.filter(|n| !n.is_empty()).map(str::to_owned).into_iter().collect();
            lines.push(format!("Y={}", s.number(p[0][0], 3)));
            lines.push(format!("X={}", s.number(p[0][1], 3)));
            lines.extend(n.levels.first().copied().flatten().map(|z| format!("Z={}", s.number(z, 3))));
            for (k, l) in lines.iter().enumerate() {
                pen.text(at(1.4, 0.6 - k as f64 * 5.0 / 3.0), h, 0.0, l, [0, 0]);
            }
        }
        Shape::Pin { .. } | Shape::Field { .. } => return None,
    }
    Some(pen.out)
}

/// Yerleşimin düz (dönmemiş, ölçeksiz) hali.
pub(crate) fn placement(like: &Entity, name: String, p: P3) -> Entity {
    let mut e = like.like(Kind::Insert, vec![p[0], p[1], p[2], 1.0, 1.0, 1.0, 0.0, 0.0, 0.0], vec![1, 1]);
    e.s = vec![Some(name)];
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dim(shape: Shape, points: &[P2]) -> f64 {
        value(&Note::new(shape, points.to_vec()), &DimStyle::default(), &Outside::default()).unwrap()
    }

    #[test]
    fn measured_values() {
        let (a, b) = ([0.0, 0.0], [30.0, 40.0]);
        assert_eq!(dim(Shape::Aligned, &[a, b, [0.0, 50.0]]), 50.0);
        assert!((dim(Shape::Linear { angle: 0.0 }, &[a, b, [0.0, 50.0]]) - 30.0).abs() < 1e-12);
        assert!((dim(Shape::Linear { angle: 90.0 }, &[a, b, [0.0, 50.0]]) - 40.0).abs() < 1e-12);
        // 45°'ye izdüşüm: (30+40)/√2
        assert!((dim(Shape::Linear { angle: 45.0 }, &[a, b, [0.0, 50.0]]) - 70.0 / 2f64.sqrt()).abs() < 1e-12);
        assert_eq!(dim(Shape::Diameter, &[a, [3.0, 4.0], b]), 10.0);
        // çeyrek daire
        let q = dim(Shape::ArcLength, &[a, [10.0, 0.0], [0.0, 10.0], [8.0, 8.0]]);
        assert!((q - 5.0 * std::f64::consts::PI).abs() < 1e-12);
        assert_eq!(dim(Shape::Ordinate { x: true }, &[b, a]), 30.0);
        // kesişen iki doğru: içine tıklanan açı
        let l = [[-10.0, 0.0], [10.0, 0.0], [-10.0, -10.0], [10.0, 10.0]];
        let at = |p: P2| dim(Shape::Angle, &[l[0], l[1], l[2], l[3], p]);
        assert!((at([5.0, 1.0]) - 45.0).abs() < 1e-9 && (at([-1.0, 5.0]) - 135.0).abs() < 1e-9 && (at([-5.0, -1.0]) - 45.0).abs() < 1e-9);
        // ortak köşeden: dıştaki açı 300°
        let c = [a, [10.0, 0.0], a, [5.0, 5.0 * 3f64.sqrt()]];
        let at = |p: P2| dim(Shape::Angle, &[c[0], c[1], c[2], c[3], p]);
        assert!((at([5.0, 2.0]) - 60.0).abs() < 1e-9 && (at([-5.0, 2.0]) - 300.0).abs() < 1e-9);
    }

    #[test]
    fn written_values() {
        let mut s = DimStyle { digits: 3, suffix: true, tolerance: Some([0.02, 0.01]), ..Default::default() };
        assert_eq!(s.length(12.34567), "12.346 +0.020/-0.010 m");
        (s.tolerance, s.unit, s.comma, s.digits) = (Some([0.005, 0.005]), "cm".into(), true, 1);
        assert_eq!(s.length(12.34567), "1234,6 ±0,5 cm");
        assert_eq!(s.angle(90.0), "100,0000ᵍ");
        (s.angle_unit, s.angle_digits, s.comma) = (AngleUnit::Dms, 4, false);
        // 59.9996″ yukarı yuvarlanınca dakika da ilerler
        assert_eq!((s.angle(45.5), s.angle(29.99999999)), ("45°30'00\"".into(), "30°00'00\"".into()));
        s.angle_digits = 6;
        assert_eq!(s.angle(12.0 + 34.0 / 60.0 + 56.789 / 3600.0), "12°34'56.79\"");
        assert_eq!(DimStyle::default().length(-0.001), "0.00");
    }
}
