//! Okuma. Dosya bir kez baştan sona gezilir; nokta adıyla verilen yerler (`pntRef`) ve birim en sonda uygulanır, çünkü
//! gösterdikleri nokta ve `Units` bölümü dosyada sonra gelebilir.

use crate::{Alignment, Element, Error, LandXml, Point, Profile, Shape, ShapeKind, StationEquation, Surface, Vertex, P3};
use quick_xml::errors::SyntaxError;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::borrow::Cow;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tag {
    Units,
    Surface,
    P,
    F,
    Breakline,
    Boundary,
    DataPoints,
    List2,
    List3,
    CgPoint,
    Alignment,
    Parcel,
    PlanFeature,
    Property,
    CoordGeom,
    Line,
    Curve,
    Spiral,
    Irregular,
    Chain,
    Start,
    End,
    Center,
    Pi,
    ProfAlign,
    Vertex,
    Equation,
    /// okunmayan, sayısı bildirilen bölüm
    Skipped,
    Other,
}

impl Tag {
    fn of(name: &str) -> Tag {
        use Tag::*;
        match name {
            "Metric" | "Imperial" => Units,
            "Surface" => Surface,
            "P" => P,
            "F" => F,
            "Breakline" => Breakline,
            "Boundary" => Boundary,
            "DataPoints" => DataPoints,
            "PntList2D" => List2,
            "PntList3D" => List3,
            "CgPoint" => CgPoint,
            "Alignment" => Alignment,
            "Parcel" => Parcel,
            "PlanFeature" => PlanFeature,
            "Property" => Property,
            "CoordGeom" => CoordGeom,
            "Line" => Line,
            "Curve" => Curve,
            "Spiral" => Spiral,
            "IrregularLine" => Irregular,
            "Chain" => Chain,
            "Start" => Start,
            "End" => End,
            "Center" => Center,
            "PI" => Pi,
            "ProfAlign" => ProfAlign,
            "PVI" | "ParaCurve" | "UnsymParaCurve" | "CircCurve" => Vertex,
            "StaEquation" => Equation,
            "PipeNetworks" | "Roadways" | "Survey" | "GradeModel" | "Monuments" | "CrossSects" | "Superelevation" | "Cant" | "Contours" => {
                Skipped
            }
            _ => Other,
        }
    }
    /// İçindeki yazı okunur.
    fn has_text(self) -> bool {
        use Tag::*;
        matches!(self, P | F | List2 | List3 | CgPoint | Chain | Start | End | Center | Pi | Vertex)
    }
}

/// Yazılı ya da adla gösterilen nokta (dosyanın birimiyle).
#[derive(Clone, Debug, Default)]
struct Place {
    p: Option<P3>,
    name: Option<String>,
}

/// Kurulmakta olan geometri elemanı.
#[derive(Default)]
struct Raw {
    tag: Option<Tag>,
    start: Place,
    end: Place,
    center: Place,
    pi: Place,
    path: Vec<Place>,
    left: Option<bool>,
    r: Option<f64>,
    spiral: (f64, [f64; 2], Option<String>),
}

/// Nokta adından sırasına. Adlar 1, 2, 3… ise (çoğu dosya) sözlük kurulmaz.
#[derive(Default)]
struct Ids {
    len: u32,
    named: Option<HashMap<String, u32>>,
}
impl Ids {
    fn push(&mut self, name: Option<String>) {
        let at = self.len;
        self.len += 1;
        let name = name.unwrap_or_else(|| self.len.to_string());
        if self.named.is_none() && name.parse() == Ok(self.len) && !name.starts_with(['0', '+']) {
            return;
        }
        let named = self.named.get_or_insert_with(|| (0..at).map(|i| ((i + 1).to_string(), i)).collect());
        named.insert(name, at);
    }
    fn get(&self, name: &str) -> Option<u32> {
        match &self.named {
            Some(m) => m.get(name).copied(),
            None => name.parse::<u32>().ok().filter(|i| (1..=self.len).contains(i) && !name.starts_with(['0', '+'])).map(|i| i - 1),
        }
    }
}

fn numbers(t: &str) -> impl Iterator<Item = f64> + '_ {
    t.split_ascii_whitespace().filter_map(|w| w.parse().ok())
}

/// "kuzey doğu [kot]"
fn place(t: &str) -> Option<P3> {
    let mut v = numbers(t);
    let (n, e) = (v.next()?, v.next()?);
    (n.is_finite() && e.is_finite()).then(|| [e, n, v.next().unwrap_or(f64::NAN)])
}

/// Aliymanın yarıçapı "INF", 0 ya da yazıcının en büyük sayısıdır.
fn radius(t: Option<Cow<str>>) -> f64 {
    let r = t.and_then(|t| t.trim().parse::<f64>().ok()).unwrap_or(f64::INFINITY).abs();
    if r == 0.0 || r.is_nan() || r > 1e9 {
        f64::INFINITY
    } else {
        r
    }
}

fn attr<'a>(e: &BytesStart<'a>, name: &str) -> Option<Cow<'a, str>> {
    let found = e.attributes().with_checks(false).flatten().find(|a| a.key.local_name().as_ref() == name)?;
    // çözülemeyen varlık (&…;) adı düşürmesin
    let value = found.normalized_value(XmlVersion::Implicit1_0).map(Cow::into_owned);
    Some(Cow::Owned(value.unwrap_or_else(|_| found.value.to_string())))
}
fn number(e: &BytesStart, name: &str) -> Option<f64> {
    attr(e, name)?.trim().parse().ok().filter(|v: &f64| v.is_finite())
}

/// Bayt sırası işareti, sonra XML bildirimi; ikisi de yoksa ya da yanlışsa UTF-8 ve Windows-1254 denenir.
fn decode(bytes: &[u8]) -> Cow<'_, str> {
    if let Some((e, skip)) = encoding_rs::Encoding::for_bom(bytes) {
        return e.decode_without_bom_handling(&bytes[skip..]).0;
    }
    if let Ok(t) = std::str::from_utf8(bytes) {
        return t.into();
    }
    let head = &bytes[..bytes.len().min(200)];
    let declared = memchr::memmem::find(head, b"encoding").and_then(|i| {
        let rest = &head[i + 8..];
        let from = rest.iter().position(|b| b"\"'".contains(b))? + 1;
        let to = rest[from..].iter().position(|b| b"\"'".contains(b))?;
        encoding_rs::Encoding::for_label(&rest[from..from + to])
    });
    let e = declared.filter(|e| *e != encoding_rs::UTF_8).unwrap_or(encoding_rs::WINDOWS_1254);
    e.decode_without_bom_handling(bytes).0
}

pub fn read(bytes: &[u8]) -> Result<LandXml, Error> {
    if !crate::is_landxml(bytes) {
        return Err(Error::NotLandXml);
    }
    let text = decode(bytes);
    let mut xml = Reader::from_str(&text);
    let c = xml.config_mut();
    (c.check_end_names, c.allow_dangling_amp) = (false, true);
    let mut r = State { out: LandXml { unit: ("meter".into(), 1.0), ..Default::default() }, ..Default::default() };
    loop {
        let event = match xml.read_event() {
            Ok(e) => e,
            Err(quick_xml::Error::Syntax(e)) if e != SyntaxError::InvalidBangMarkup => return Err(Error::Truncated),
            Err(e) => return Err(Error::Corrupt(xml.error_position(), e.to_string())),
        };
        match event {
            Event::Start(e) => r.start(&e),
            Event::Empty(e) => {
                r.start(&e);
                r.end();
            }
            Event::End(_) => r.end(),
            Event::Text(t) if r.stack.last().is_some_and(|t| t.has_text()) => r.text.push_str(&t),
            Event::CData(t) if r.stack.last().is_some_and(|t| t.has_text()) => r.text.push_str(&t),
            Event::Eof => break,
            _ => {}
        }
    }
    if !r.stack.is_empty() {
        return Err(Error::Truncated);
    }
    Ok(r.finish())
}

/// Geometrinin sahibi: `out.alignments` ya da `out.shapes` içindeki sırası.
#[derive(Clone, Copy)]
enum Owner {
    Alignment(usize),
    Shape(usize),
}

#[derive(Default)]
struct State {
    out: LandXml,
    /// içinde bulunulan etiketler
    stack: Vec<Tag>,
    text: String,
    owners: Vec<Owner>,
    surface: Option<Surface>,
    ids: Ids,
    /// okunan yüzey noktasının adı
    id: Option<String>,
    face_hidden: bool,
    line: Vec<P3>,
    point: (Option<String>, String, Option<String>),
    /// adıyla gösterilebilen noktalar
    named: HashMap<String, Place>,
    place_name: Option<String>,
    raw: Raw,
    raws: Vec<(Owner, Raw)>,
    centers: Vec<(usize, Place)>,
    vertex: Vertex,
}

impl State {
    fn alignment(&mut self) -> Option<&mut Alignment> {
        match self.owners.last()? {
            Owner::Alignment(i) => self.out.alignments.get_mut(*i),
            Owner::Shape(_) => None,
        }
    }

    fn start(&mut self, e: &BytesStart) {
        let own = |name: &str| attr(e, name).map(Cow::into_owned);
        let mut tag = Tag::of(e.local_name().as_ref());
        // atlanan bölümün içinden yalnız noktalar alınır (ölçü bölümünün yer kontrol noktaları)
        if tag != Tag::CgPoint && self.stack.contains(&Tag::Skipped) {
            tag = Tag::Other;
        }
        if tag.has_text() {
            self.text.clear();
        }
        match tag {
            Tag::Skipped => *self.out.skipped.entry(e.local_name().as_ref().to_owned()).or_default() += 1,
            Tag::Units => {
                if let Some(u) = attr(e, "linearUnit") {
                    self.out.unit = (u.trim().to_owned(), metres(u.trim()));
                }
            }
            Tag::Surface => {
                // adsız yüzey, üçgenli yüzeylerin sırasıyla adlanır (şartname)
                let n = self.out.surfaces.iter().filter(|s| !s.faces.is_empty()).count() + 1;
                self.surface = Some(Surface { name: own("name").unwrap_or_else(|| format!("Yüzey {n}")), ..Default::default() });
                self.ids = Ids::default();
            }
            Tag::P => self.id = own("id"),
            Tag::F => self.face_hidden = attr(e, "i").is_some_and(|i| i.trim() == "1"),
            Tag::Breakline | Tag::Boundary => self.line.clear(),
            Tag::CgPoint => self.point = (own("name"), own("code").or_else(|| own("desc")).unwrap_or_default(), own("pntRef")),
            Tag::Alignment => {
                self.owners.push(Owner::Alignment(self.out.alignments.len()));
                let (name, start) = (own("name").unwrap_or_default(), number(e, "staStart").unwrap_or(0.0));
                self.out.alignments.push(Alignment { name, start, ..Default::default() });
            }
            Tag::Parcel | Tag::PlanFeature => {
                self.owners.push(Owner::Shape(self.out.shapes.len()));
                let kind = if tag == Tag::Parcel { ShapeKind::Parcel } else { ShapeKind::Feature };
                self.out.shapes.push(Shape { kind, name: own("name").unwrap_or_default(), layer: None, center: None, elements: vec![] });
            }
            Tag::Property => {
                if let (Some(Owner::Shape(i)), Some("layer")) = (self.owners.last(), attr(e, "label").as_deref()) {
                    self.out.shapes[*i].layer = own("value").filter(|v| !v.trim().is_empty());
                }
            }
            Tag::Line | Tag::Curve | Tag::Spiral | Tag::Irregular | Tag::Chain if self.stack.last() == Some(&Tag::CoordGeom) => {
                let left = attr(e, "rot").and_then(|r| match r.trim() {
                    "ccw" => Some(true),
                    "cw" => Some(false),
                    _ => None,
                });
                let ends = [radius(attr(e, "radiusStart")), radius(attr(e, "radiusEnd"))];
                self.raw = Raw {
                    tag: Some(tag),
                    left,
                    r: number(e, "radius").map(f64::abs).filter(|r| *r > 0.0),
                    spiral: (number(e, "length").unwrap_or(0.0), ends, own("spiType").filter(|t| t.trim() != "clothoid")),
                    ..Default::default()
                };
            }
            Tag::Start | Tag::End | Tag::Center | Tag::Pi => self.place_name = own("pntRef"),
            Tag::ProfAlign => {
                let name = own("name").unwrap_or_default();
                if let Some(a) = self.alignment() {
                    a.profiles.push(Profile { name, vertices: vec![] });
                }
            }
            Tag::Vertex => {
                let half = number(e, "length").unwrap_or(0.0) / 2.0;
                let side = |n: &str| number(e, n).unwrap_or(half).max(0.0);
                self.vertex =
                    Vertex { l: [side("lengthIn"), side("lengthOut")], r: number(e, "radius").map(f64::abs), ..Default::default() };
            }
            Tag::Equation => {
                let value = |n: &str| number(e, n);
                let q = StationEquation {
                    at: value("staInternal").unwrap_or(f64::NAN),
                    back: value("staBack"),
                    ahead: value("staAhead").unwrap_or(f64::NAN),
                    decreasing: attr(e, "staIncrement").is_some_and(|v| v.trim() == "decreasing"),
                };
                if let Some(a) = self.alignment() {
                    a.equations.push(q);
                }
            }
            _ => {}
        }
        self.stack.push(tag);
    }

    fn end(&mut self) {
        let Some(tag) = self.stack.pop() else { return };
        let parent = self.stack.last().copied();
        match tag {
            Tag::P => {
                let mut v = numbers(&self.text);
                if let (Some(s), Some(n), Some(e), Some(z)) = (self.surface.as_mut(), v.next(), v.next(), v.next()) {
                    s.points.push([e, n, z]);
                    self.ids.push(self.id.take());
                }
            }
            Tag::F if !self.face_hidden => self.face(),
            Tag::List2 | Tag::List3 => self.list(if tag == Tag::List3 { 3 } else { 2 }, parent),
            Tag::Breakline | Tag::Boundary => {
                let line = std::mem::take(&mut self.line);
                if let Some(s) = self.surface.as_mut().filter(|_| line.len() > 1) {
                    if tag == Tag::Breakline { &mut s.breaklines } else { &mut s.boundaries }.push(line);
                }
            }
            Tag::Surface => self.out.surfaces.extend(self.surface.take()),
            Tag::CgPoint => {
                let (name, code, of) = std::mem::take(&mut self.point);
                let p = place(&self.text);
                let name = name.unwrap_or_else(|| format!("P{}", self.out.points.len() + 1));
                self.named.insert(name.clone(), Place { p, name: of });
                self.out.points.extend(p.map(|p| Point { name, code, p }));
            }
            Tag::Alignment | Tag::Parcel | Tag::PlanFeature => {
                self.owners.pop();
            }
            Tag::Start | Tag::End | Tag::Center | Tag::Pi => {
                let place = Place { p: place(&self.text), name: self.place_name.take() };
                match (tag, parent, self.owners.last()) {
                    (Tag::Center, Some(Tag::Parcel), Some(Owner::Shape(i))) => self.centers.push((*i, place)),
                    (Tag::Start, ..) => self.raw.start = place,
                    (Tag::End, ..) => self.raw.end = place,
                    (Tag::Center, ..) => self.raw.center = place,
                    _ => self.raw.pi = place,
                }
            }
            Tag::Line | Tag::Curve | Tag::Spiral | Tag::Irregular | Tag::Chain if parent == Some(Tag::CoordGeom) => {
                if tag == Tag::Chain {
                    self.raw.path = self.text.split_ascii_whitespace().map(|n| Place { p: None, name: Some(n.to_owned()) }).collect();
                }
                let raw = std::mem::take(&mut self.raw);
                self.raws.extend(self.owners.last().map(|o| (*o, raw)));
            }
            Tag::Vertex => {
                let v: Vec<f64> = numbers(&self.text).take(2).filter(|v| v.is_finite()).collect();
                if let [s, z] = v[..] {
                    let vertex = Vertex { s, z, ..self.vertex };
                    if let Some(p) = self.alignment().and_then(|a| a.profiles.last_mut()) {
                        p.vertices.push(vertex);
                    }
                }
            }
            _ => {}
        }
    }

    fn face(&mut self) {
        let Some(s) = &mut self.surface else { return };
        let mut v = [None; 4];
        let mut n = 0;
        for (w, v) in self.text.split_ascii_whitespace().zip(&mut v) {
            *v = self.ids.get(w);
            n += 1;
        }
        match v {
            _ if n < 3 => {}
            [Some(a), Some(b), Some(c), None] if n == 3 => s.faces.push([a, b, c, c]),
            [Some(a), Some(b), Some(c), Some(d)] => s.faces.push([a, b, c, d]),
            _ => s.missing += 1,
        }
    }

    /// `n` sayılık noktalar.
    fn list(&mut self, n: usize, parent: Option<Tag>) {
        let v: Vec<f64> = numbers(&self.text).collect();
        let p =
            v.chunks_exact(n).map(|p| [p[1], p[0], p.get(2).copied().unwrap_or(f64::NAN)]).filter(|p| p[0].is_finite() && p[1].is_finite());
        match (parent, &mut self.surface) {
            (Some(Tag::Breakline | Tag::Boundary), _) => self.line.extend(p),
            (Some(Tag::DataPoints), Some(s)) => s.source.extend(p),
            (Some(Tag::Irregular), _) => self.raw.path = p.map(|p| Place { p: Some(p), name: None }).collect(),
            _ => {}
        }
    }

    fn finish(mut self) -> LandXml {
        let k = self.out.unit.1;
        let scale = |p: &mut P3| *p = p.map(|v| v * k);
        // başka noktayı gösteren nokta da olabilir; döngü sonsuz sürmesin
        let named = &self.named;
        let find = |place: &Place| -> Option<P3> {
            let mut place = place;
            for _ in 0..8 {
                if let Some(p) = place.p {
                    return Some(p.map(|v| v * k));
                }
                place = named.get(place.name.as_deref()?)?;
            }
            None
        };
        for (owner, raw) in &self.raws {
            let Some(e) = element(raw, find) else {
                self.out.without_place += 1;
                continue;
            };
            match owner {
                Owner::Alignment(i) => self.out.alignments[*i].elements.push(e.scaled(k)),
                Owner::Shape(i) => self.out.shapes[*i].elements.push(e.scaled(k)),
            }
        }
        for (i, c) in &self.centers {
            self.out.shapes[*i].center = find(c);
        }
        for s in &mut self.out.surfaces {
            if !s.faces.is_empty() {
                s.source.clear();
            }
        }
        if k != 1.0 {
            for s in &mut self.out.surfaces {
                let lines = s.breaklines.iter_mut().chain(&mut s.boundaries).flatten();
                s.points.iter_mut().chain(&mut s.source).chain(lines).for_each(scale);
            }
            self.out.points.iter_mut().for_each(|p| scale(&mut p.p));
            for a in &mut self.out.alignments {
                a.start *= k;
                for e in &mut a.equations {
                    (e.at, e.back, e.ahead) = (e.at * k, e.back.map(|b| b * k), e.ahead * k);
                }
                for v in a.profiles.iter_mut().flat_map(|p| &mut p.vertices) {
                    *v = Vertex { s: v.s * k, z: v.z * k, l: v.l.map(|l| l * k), r: v.r.map(|r| r * k) };
                }
            }
        }
        self.out
    }
}

/// Uzunluk biriminin metre karşılığı.
fn metres(unit: &str) -> f64 {
    match unit {
        "millimeter" => 0.001,
        "centimeter" => 0.01,
        "kilometer" => 1000.0,
        "foot" => 0.3048,
        "USSurveyFoot" => 1200.0 / 3937.0,
        "inch" => 0.0254,
        "mile" => 1609.344,
        _ => 1.0,
    }
}

/// Noktaları bulunan eleman; uçları ya da kurpta merkezi eksikse yok.
fn element(raw: &Raw, find: impl Fn(&Place) -> Option<P3>) -> Option<Element> {
    if matches!(raw.tag, Some(Tag::Irregular | Tag::Chain)) {
        let p: Vec<P3> = raw.path.iter().map(find).collect::<Option<_>>()?;
        return (p.len() > 1).then_some(Element::Path(p));
    }
    let (a, b) = (find(&raw.start)?, find(&raw.end)?);
    Some(match raw.tag? {
        Tag::Curve => Element::Curve { a, b, c: find(&raw.center)?, r: raw.r, left: raw.left },
        Tag::Spiral => {
            let (length, r, other) = raw.spiral.clone();
            let pi = find(&raw.pi)?;
            // yönü yazılmamışsa ilk teğetten sona dönüş
            let turn = (pi[0] - a[0]) * (b[1] - a[1]) - (pi[1] - a[1]) * (b[0] - a[0]);
            Element::Spiral { a, b, pi, length, r, left: raw.left.unwrap_or(turn > 0.0), other }
        }
        _ => Element::Line([a, b]),
    })
}

impl Element {
    /// Noktalar dışındaki boylar metreye çevrilir.
    fn scaled(mut self, k: f64) -> Element {
        match &mut self {
            Element::Curve { r, .. } => *r = r.map(|r| r * k),
            Element::Spiral { length, r, .. } => {
                *length *= k;
                *r = r.map(|r| r * k);
            }
            _ => {}
        }
        self
    }
}
