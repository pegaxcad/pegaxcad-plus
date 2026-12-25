//! KML ve KMZ. Okumanın şartnamesi `kaynak/kotlin/KmlReader.kt`'dir (klasör yolu → katman, stil, StyleMap, iç sınırlar) ve
//! çıktısı onunla karşılaştırılır (`pegax-diff --kml`). Yazma `KmlExport.kt` düzenindedir: her katman bir klasör, adı ya da
//! alanı olan nesne kendi yer imi, geri kalan çizgiler katman ve renk başına tek yer imi (yüz binlerce yer imi Google
//! Earth'ü kilitler). Hakemden ayrılan yeri: koordinat 11 ondalıkla (1 µm) ve kotuyla yazılır, kullanıcı alanları saklanır.

use crate::xml::{self, escape, Node};
use crate::{open_ring, zip, Collection, Error, Feature, Geometry, GEOGRAPHIC, P3};
use std::collections::HashMap;
use std::fmt::Write;

#[derive(Clone, Copy)]
struct Style {
    line: u32,
    poly: u32,
    fill: bool,
    alpha: u32,
}
const PLAIN: Style = Style { line: 0xFF_FFFF, poly: 0xFF_FFFF, fill: true, alpha: 255 };

/// KMZ ise içindeki KML (doc.kml öncelikli).
fn document(bytes: &[u8]) -> Result<std::borrow::Cow<'_, [u8]>, Error> {
    if !zip::is_zip(bytes) {
        return Ok(bytes.into());
    }
    let names = zip::names(bytes)?;
    let kml = |n: &&String| n.to_lowercase().ends_with(".kml");
    let doc = |n: &&String| n.to_lowercase().rsplit('/').next() == Some("doc.kml");
    let name = names.iter().find(doc).or_else(|| names.iter().find(kml)).ok_or(Error::Empty)?;
    Ok(zip::read(bytes, name)?.into())
}

pub fn read(bytes: &[u8]) -> Result<Collection, Error> {
    let root = xml::parse(&document(bytes)?)?;
    let mut r = Reader { styles: HashMap::new(), maps: HashMap::new(), out: Collection { epsg: Some(GEOGRAPHIC), ..Default::default() } };
    let (mut styles, mut maps) = (vec![], vec![]);
    root.deep("Style", &mut styles);
    root.deep("StyleMap", &mut maps);
    for s in styles {
        if let Some(id) = s.attr("id").filter(|i| !i.is_empty()) {
            r.styles.insert(id.to_owned(), style(s));
        }
    }
    for m in maps {
        let normal = m.all("Pair").filter(|p| p.value("key") == Some("normal")).filter_map(|p| p.value("styleUrl")).last();
        if let (Some(id), Some(url)) = (m.attr("id").filter(|i| !i.is_empty()), normal) {
            r.maps.insert(id.to_owned(), url.trim_start_matches('#').to_owned());
        }
    }
    r.walk(&root, "");
    if r.out.features.is_empty() {
        return Err(Error::Empty);
    }
    Ok(r.out)
}

struct Reader {
    styles: HashMap<String, Style>,
    maps: HashMap<String, String>,
    out: Collection,
}

impl Reader {
    fn walk(&mut self, n: &Node, path: &str) {
        for k in &n.kids {
            match &k.name[..] {
                "Folder" | "Document" => {
                    let name = k.child("name").map_or(String::new(), |n| n.full().trim().to_owned());
                    let path = match (name.is_empty(), path.is_empty()) {
                        (true, _) => path.to_owned(),
                        (_, true) => name,
                        _ => format!("{path} / {name}"),
                    };
                    self.walk(k, &path);
                }
                "Placemark" => self.placemark(k, path),
                _ => {}
            }
        }
    }

    fn placemark(&mut self, p: &Node, path: &str) {
        let style = p.child("Style").map_or_else(|| self.resolve(p.value("styleUrl")), style);
        let layer = if path.is_empty() { "KML" } else { path };
        let f = Feature {
            layer: layer.replace('\n', " ").chars().take(120).collect(),
            name: p.child("name").map_or(String::new(), |n| n.full().trim().to_owned()),
            data: data(p),
            color: Some(style.line),
            fill: (style.fill && style.alpha > 8).then_some(style.poly),
            geometry: Geometry::Line(vec![]),
        };
        let before = self.out.features.len();
        self.geometry(p, &f);
        if self.out.features.len() == before {
            self.out.skipped += 1;
        }
    }

    fn geometry(&mut self, n: &Node, f: &Feature) {
        for k in &n.kids {
            let g = match &k.name[..] {
                "Point" => coordinates(k).first().map(|p| Geometry::Point(*p)),
                "LineString" => Some(Geometry::Line(coordinates(k))).filter(|g| g.points().count() >= 2),
                // halka tek başına alandır; dolgusu yoktur
                "LinearRing" => Some(Geometry::Area(vec![coordinates(k)])).filter(|g| g.points().count() >= 2),
                "Polygon" => {
                    let ring = |b: &Node| b.child("LinearRing").map(coordinates).filter(|r| r.len() >= 3);
                    k.child("outerBoundaryIs").and_then(ring).map(|outer| {
                        let mut inner = vec![];
                        k.deep("innerBoundaryIs", &mut inner);
                        Geometry::Area(std::iter::once(outer).chain(inner.into_iter().filter_map(ring)).collect())
                    })
                }
                "MultiGeometry" => {
                    self.geometry(k, f);
                    None
                }
                _ => None,
            };
            if let Some(geometry) = g {
                let fill = f.fill.filter(|_| k.name == "Polygon");
                self.out.features.push(Feature { geometry, fill, ..f.clone() });
            }
        }
    }

    fn resolve(&self, url: Option<&str>) -> Style {
        let Some(id) = url.map(|u| u.trim_start_matches('#')) else { return PLAIN };
        let found = self.styles.get(id).or_else(|| self.styles.get(self.maps.get(id)?));
        found.copied().unwrap_or(PLAIN)
    }
}

/// ExtendedData: `Data name=… / value` ve `SchemaData / SimpleData`.
fn data(p: &Node) -> Vec<(String, String)> {
    let Some(x) = p.child("ExtendedData") else { return vec![] };
    let own = x.all("Data").filter_map(|d| Some((d.attr("name")?.to_owned(), d.child("value")?.full().trim().to_owned())));
    let simple =
        x.all("SchemaData").flat_map(|s| s.all("SimpleData")).filter_map(|d| Some((d.attr("name")?.to_owned(), d.text.trim().to_owned())));
    own.chain(simple).collect()
}

/// `boylam,enlem[,yükseklik]` listesi; yüksekliği 0 olan ya da yazılmayan nokta kotsuzdur.
fn coordinates(n: &Node) -> Vec<P3> {
    let Some(c) = n.child("coordinates") else { return vec![] };
    let point = |t: &str| {
        let mut v = t.split(',');
        let mut num = || v.next().and_then(|s| s.parse::<f64>().ok());
        let (lon, lat, z) = (num()?, num()?, num());
        (lat.abs() <= 90.0 && lon.abs() <= 180.0).then_some([lon, lat, z.filter(|z| *z != 0.0).unwrap_or(f64::NAN)])
    };
    c.full().split_whitespace().filter_map(point).collect()
}

fn style(n: &Node) -> Style {
    let mut s = PLAIN;
    let line = n.child("LineStyle");
    if let Some(c) = line.and_then(|l| l.value("color")) {
        s.line = color(c).0;
    }
    if let Some(p) = n.child("PolyStyle") {
        if let Some(c) = p.value("color") {
            (s.poly, s.alpha) = color(c);
        }
        if let Some(f) = p.value("fill") {
            s.fill = f != "0";
        }
    }
    if let (Some(c), None) = (n.child("IconStyle").and_then(|i| i.value("color")), line) {
        s.line = color(c).0;
    }
    s
}
/// aabbggrr → 0xRRGGBB, saydamlık.
fn color(s: &str) -> (u32, u32) {
    let h = s.trim_start_matches('#');
    match u64::from_str_radix(h, 16) {
        Ok(v) if h.len() >= 8 => {
            let alpha = h.get(..2).and_then(|a| u32::from_str_radix(a, 16).ok()).unwrap_or(255);
            (((v & 255) << 16 | v & 0xFF00 | v >> 16 & 255) as u32, alpha)
        }
        _ => (0xFF_FFFF, 255),
    }
}

/// Coğrafi koordinatlı nesneler. `area`: sırasındaki alanın açıklaması (dildeki metniyle).
pub fn write(features: &[Feature], title: &str, area: impl Fn(usize) -> String) -> String {
    let abgr = |c: u32, alpha: u32| format!("{alpha:02x}{:02x}{:02x}{:02x}", c & 255, c >> 8 & 255, c >> 16 & 255);
    // siyah çizgi koyu zeminde kaybolmasın (hakem)
    let seen = |f: &Feature| {
        let c = f.color.or(f.fill).unwrap_or(0xF5_B83D);
        if (c >> 16 & 255) + (c >> 8 & 255) + (c & 255) < 60 {
            0xF5_B83D
        } else {
            c
        }
    };
    let coordinate = |p: &P3| {
        let mut s = format!("{:.11},{:.11}", p[0], p[1]);
        if p[2].is_finite() {
            let _ = write!(s, ",{}", p[2]);
        }
        s
    };
    let list = |r: &[P3], closed: bool| r.iter().chain(r.first().filter(|_| closed)).map(coordinate).collect::<Vec<_>>().join(" ");
    let mut styles: Vec<u32> = vec![];
    let mut layers: Vec<(&str, Vec<(usize, &Feature)>)> = vec![];
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (i, f) in features.iter().enumerate() {
        let c = seen(f);
        if !styles.contains(&c) {
            styles.push(c);
        }
        let k = *index.entry(&f.layer).or_insert(layers.len());
        if k == layers.len() {
            layers.push((&f.layer, vec![]));
        }
        layers[k].1.push((i, f));
    }
    let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<kml xmlns=\"http://www.opengis.net/kml/2.2\">\n<Document>\n");
    let _ = writeln!(o, "<name>{}</name>", escape(title));
    for c in &styles {
        let line = format!("<LineStyle><color>{}</color><width>2</width></LineStyle>", abgr(*c, 255));
        let icon = "<scale>0.7</scale><Icon><href>http://maps.google.com/mapfiles/kml/shapes/placemark_circle.png</href></Icon></IconStyle><LabelStyle><scale>0.8</scale></LabelStyle>";
        let _ = writeln!(o, "<Style id=\"s{c:06x}\">{line}<PolyStyle><fill>0</fill></PolyStyle></Style>");
        let _ = writeln!(o, "<Style id=\"s{c:06x}p\">{line}<PolyStyle><color>{}</color></PolyStyle></Style>", abgr(*c, 64));
        let _ = writeln!(o, "<Style id=\"s{c:06x}n\"><IconStyle><color>{}</color>{icon}</Style>", abgr(*c, 255));
    }
    for (layer, list_of) in &layers {
        let _ = writeln!(o, "<Folder><name>{}</name>", escape(layer));
        let own = |f: &Feature| !f.name.is_empty() || !f.data.is_empty() || !matches!(f.geometry, Geometry::Line(_));
        let mut merged: Vec<(u32, String)> = vec![];
        for (i, f) in list_of {
            let c = seen(f);
            let body = match &f.geometry {
                Geometry::Point(p) => format!("<Point><coordinates>{}</coordinates></Point>", coordinate(p)),
                Geometry::Line(l) => {
                    format!("<LineString><tessellate>1</tessellate><coordinates>{}</coordinates></LineString>", list(l, false))
                }
                Geometry::Area(r) => {
                    let mut s = String::from("<Polygon><tessellate>1</tessellate>");
                    for (k, r) in r.iter().enumerate() {
                        let tag = if k == 0 { "outerBoundaryIs" } else { "innerBoundaryIs" };
                        let _ = write!(s, "<{tag}><LinearRing><coordinates>{}</coordinates></LinearRing></{tag}>", list(r, true));
                    }
                    s + "</Polygon>"
                }
            };
            if !own(f) {
                match merged.iter_mut().find(|m| m.0 == c) {
                    Some(m) => m.1 += &body,
                    None => merged.push((c, body)),
                }
                continue;
            }
            let _ = write!(o, "<Placemark><name>{}</name>", escape(&f.name));
            let mut kind = "";
            if let Geometry::Area(_) = f.geometry {
                let _ = write!(o, "<description>{}</description>", escape(&area(*i)));
                kind = if f.fill.is_some() { "p" } else { "" };
            } else if let Geometry::Point(_) = f.geometry {
                kind = "n";
            }
            let _ = write!(o, "<styleUrl>#s{c:06x}{kind}</styleUrl>");
            if !f.data.is_empty() {
                let item = |(k, v): &(String, String)| format!("<Data name=\"{}\"><value>{}</value></Data>", escape(k), escape(v));
                let _ = write!(o, "<ExtendedData>{}</ExtendedData>", f.data.iter().map(item).collect::<String>());
            }
            let _ = writeln!(o, "{body}</Placemark>");
        }
        for (c, body) in merged {
            let _ = writeln!(o, "<Placemark><styleUrl>#s{c:06x}</styleUrl><MultiGeometry>{body}</MultiGeometry></Placemark>");
        }
        o += "</Folder>\n";
    }
    o + "</Document>\n</kml>\n"
}

/// İçinde doc.kml olan ZIP.
pub fn kmz(kml: &str) -> Vec<u8> {
    zip::write(&[("doc.kml", kml.as_bytes())])
}

/// Okunan halkalar kapanış tekrarıyla gelir (hakemle aynı); alanın köşeleri için.
pub fn rings(g: &Geometry) -> Vec<Vec<P3>> {
    match g {
        Geometry::Area(r) => r.iter().map(|r| open_ring(r.clone())).collect(),
        _ => vec![],
    }
}
