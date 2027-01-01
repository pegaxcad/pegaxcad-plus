//! Ekran etiketleri: nokta adı, kotu, kodu; kenar uzunluğu, köşe kotu, semt ve eğim; alanın adı ve alanı. Çizime karışmaz;
//! yazı ekranda sabit boydadır, bu yüzden görünen yer ve pikselin boyu değişince yeniden bulunur.

use crate::index::Index;
use crate::link::{Link, Shows};
use crate::note::{LabelStyle, Target};
use crate::prims::{Box4, P2};
use crate::track::Track;
use crate::{Editor, Fault};
use pegax_geom::math::{atan2, cos, hypot, sin, to_degrees};
use pegax_model::{Entity, Kind};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f64::consts::PI;

/// Açık etiketler.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tags {
    pub name: bool,
    pub level: bool,
    pub code: bool,
    pub length: bool,
    pub corner: bool,
    /// semt ve eğim
    pub bearing: bool,
    pub area_name: bool,
    pub area: bool,
    /// yüzeyin köşe kotları; nesnelerden değil, verilen noktalardan ([`View::levels`])
    pub triangle: bool,
}
/// Etiketin türü; ekrandaki yeri ve rengi bundan bulunur (arayüzde `ui/tags.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Shown {
    AreaName,
    Area,
    Name,
    Level,
    Code,
    Corner,
    Length,
    Bearing,
    Triangle,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    /// kaynağı; yüzeyin köşesinde `None`
    pub id: Option<u32>,
    pub shown: Shown,
    pub at: P2,
    /// yazının x ekseninden dönüklüğü, radyan; okunur yönde
    pub turn: f64,
    pub text: String,
}
/// Görünen yer.
pub struct View<'a> {
    pub seen: Box4,
    /// bir pikselin dünyadaki boyu
    pub pixel: f64,
    /// yazının ekrandaki boyu, piksel
    pub size: f64,
    /// çakışan yazılmaz
    pub apart: bool,
    pub visible: &'a [bool],
    /// görünen yerdeki yüzey köşeleri
    pub levels: &'a [[f64; 3]],
}
/// Ekrana sığan etiket; bundan çoğu okunmaz da.
pub const MOST: usize = 4000;
/// Bir harfin eni, yazı boyunun katı.
/// Bundan çok köşesi aynı kotta olan çizgiye kot bir kez yazılır.
const FLAT: usize = 12;
const LETTER: f64 = 0.62;
/// Noktanın yanındaki etiketin merkezden uzaklığı, yazı boyunun katı.
const ASIDE: f64 = 1.05;

/// Ekranda dolu yerler: kare göz başına oraya değen kutular.
struct Taken {
    cell: f64,
    boxes: Vec<Box4>,
    of: HashMap<(i64, i64), Vec<u32>>,
}
impl Taken {
    fn new(cell: f64) -> Taken {
        Taken { cell, boxes: vec![], of: HashMap::new() }
    }
    fn cells(&self, b: &Box4) -> impl Iterator<Item = (i64, i64)> {
        let c = |v: f64| (v / self.cell).floor() as i64;
        let (x, y) = (c(b[0])..=c(b[2]), c(b[1])..=c(b[3]));
        x.flat_map(move |i| y.clone().map(move |j| (i, j)))
    }
    /// Yer boşsa alır.
    fn take(&mut self, b: Box4) -> bool {
        let free = self.cells(&b).all(|c| self.of.get(&c).is_none_or(|l| l.iter().all(|k| !hits(&self.boxes[*k as usize], &b))));
        if free {
            let k = self.boxes.len() as u32;
            for c in self.cells(&b).collect::<Vec<_>>() {
                self.of.entry(c).or_default().push(k);
            }
            self.boxes.push(b);
        }
        free
    }
}
/// Kenarı değen kutular çakışmış sayılmaz.
fn hits(a: &Box4, b: &Box4) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}
/// Yazının okunur doğrultusu: −90°'den büyük, +90°'ye kadar.
fn upright(turn: f64) -> f64 {
    let t = (turn + PI / 2.0).rem_euclid(PI);
    if t < 1e-9 {
        PI / 2.0
    } else {
        t - PI / 2.0
    }
}
/// Çizimden kısa açı yazımı: grad, dört ondalık.
fn bearing(a: P2, b: P2) -> String {
    let s = format!("{:.4}", to_degrees(atan2(b[0] - a[0], b[1] - a[1])).rem_euclid(360.0) / 0.9);
    if s.starts_with("400") {
        "0.0000".into()
    } else {
        s
    }
}
fn data<'a>(e: &'a Entity, keys: &[&str]) -> Option<&'a str> {
    let d = e.data.iter().find(|d| keys.contains(&&crate::fold(&d.0)[..]))?;
    Some(d.1.trim()).filter(|s| !s.is_empty())
}
/// Alanın nesneye yazılmış adı: verilen ad, yoksa ada ve parsel.
fn own_name(e: &Entity) -> Option<String> {
    if let Some(s) = data(e, &["ad", "name"]) {
        return Some(s.to_owned());
    }
    let parcel = data(e, &["parsel", "parselno", "parsel_no", "parcel"])?;
    Some(match data(e, &["ada", "adano", "ada_no", "block"]) {
        Some(block) => format!("{block}/{parcel}"),
        None => parcel.to_owned(),
    })
}

impl Editor {
    /// Görünen yerin etiketleri; çakışmada alan adı ve nokta adı öndedir.
    pub fn tags(&mut self, show: &Tags, v: &View) -> Vec<Tag> {
        if v.pixel.is_nan() || v.pixel <= 0.0 || !v.seen.iter().all(|x| x.is_finite()) {
            return vec![];
        }
        let h = v.size * v.pixel;
        let mut out: Vec<Tag> = vec![];
        let points = show.name || show.level || show.code;
        let lines = show.length || show.corner || show.bearing;
        let areas = show.area_name || show.area;
        let ids = if points || lines || areas { self.near(&v.seen, v.visible) } else { vec![] };
        // uzaktan bakınca milyonlarca nokta aynı yere düşer: gözde ilk gelen kalır
        let mut first: HashMap<(i64, i64), ()> = HashMap::new();
        let cell = |p: P2| ((p[0] / (2.0 * h)).floor() as i64, (p[1] / h).floor() as i64);
        let inside = |p: P2| p[0] >= v.seen[0] && p[0] <= v.seen[2] && p[1] >= v.seen[1] && p[1] <= v.seen[3];
        for id in ids {
            let e = self.doc.entities.get(id as usize);
            if e.kind() == Kind::Point {
                let f = e.f();
                let p = [f[0], f[1]];
                if !points || v.apart && first.insert(cell(p), ()).is_some() {
                    continue;
                }
                let mut put = |on: bool, shown, text: Option<String>| {
                    if let Some(text) = text.filter(|t| on && !t.is_empty()) {
                        out.push(Tag { id: Some(id), shown, at: p, turn: 0.0, text });
                    }
                };
                put(show.name, Shown::Name, e.str(0).map(str::to_owned));
                put(show.level, Shown::Level, Some(f[2]).filter(|z| !z.is_nan()).map(|z| format!("{z:.2}")));
                put(show.code, Shown::Code, e.str(1).map(str::to_owned));
                continue;
            }
            if !(lines || areas)
                || matches!(e.kind(), Kind::Text | Kind::MText | Kind::Insert | Kind::Hatch | Kind::Dimension | Kind::Solid | Kind::Ray)
                || !large(&self.index, id, 2.5 * h)
            {
                continue;
            }
            let Ok(e) = self.entity(id) else { continue };
            let Some(t) = crate::ops::to_track(&e) else { continue };
            // belgenin kotu 0 yazılmış düz çizgisi kotsuzdur
            let leveled = t.z.iter().any(|z| *z != 0.0 && !z.is_nan());
            if lines && !matches!(e.kind, Kind::Circle | Kind::Ellipse | Kind::Spline) {
                self.edges(show, v, h, (id, &t, leveled), &mut out);
            }
            if areas && t.closed && e.kind != Kind::Arc {
                let b = self.index.get(id);
                if (b[2] - b[0]).min(b[3] - b[1]) < 2.0 * h {
                    continue;
                }
                let at = crate::centroid(&crate::select::outline(&t));
                if !inside(at) {
                    continue;
                }
                let mut put = |shown, text| out.push(Tag { id: Some(id), shown, at, turn: 0.0, text });
                if show.area {
                    put(Shown::Area, format!("{:.2} m²", t.area().abs()));
                }
                if show.area_name {
                    if let Some(s) = own_name(&e).or_else(|| self.name_in(&t).map(|n| n.0)) {
                        put(Shown::AreaName, s);
                    }
                }
            }
        }
        if show.triangle {
            let levels = v.levels.iter().filter(|p| inside([p[0], p[1]]) && !(v.apart && first.insert(cell([p[0], p[1]]), ()).is_some()));
            out.extend(levels.map(|p| Tag { id: None, shown: Shown::Triangle, at: [p[0], p[1]], turn: 0.0, text: format!("{:.2}", p[2]) }));
        }
        out.sort_by_key(|t| t.shown);
        if v.apart {
            let mut taken = Taken::new(4.0 * v.size);
            out.retain(|t| taken.take(on_screen(t, v)));
        }
        out.truncate(MOST);
        out
    }
    /// Kenarların uzunluğu, semti ve eğimi, köşelerin kotu.
    fn edges(&self, show: &Tags, v: &View, h: f64, (id, t, leveled): (u32, &Track, bool), out: &mut Vec<Tag>) {
        let near = |p: P2| p[0] >= v.seen[0] && p[0] <= v.seen[2] && p[1] >= v.seen[1] && p[1] <= v.seen[3];
        if show.length || show.bearing {
            for (k, el) in t.els.iter().enumerate() {
                let (a, m, b) = (el.at(0.0), el.at(0.5), el.at(1.0));
                let long = hypot(b[0] - a[0], b[1] - a[1]);
                if !near(m) || long < 3.0 * h {
                    continue;
                }
                let turn = upright(atan2(b[1] - a[1], b[0] - a[0]));
                let mut put = |shown, text: String| {
                    // kenara sığmayan yazılmaz
                    if !v.apart || text.chars().count() as f64 * LETTER * h <= long {
                        out.push(Tag { id: Some(id), shown, at: m, turn, text });
                    }
                };
                if show.length {
                    put(Shown::Length, format!("{:.2}", el.length()));
                }
                if show.bearing {
                    let last = t.z.len().saturating_sub(1);
                    let z = |k: usize| if t.closed && k > last { t.z[0] } else { t.z[k.min(last)] };
                    let slope = leveled.then(|| (z(k + 1) - z(k)) / el.length() * 100.0).filter(|s| s.is_finite());
                    put(Shown::Bearing, slope.map_or_else(|| bearing(a, b), |s| format!("{} %{s:.1}", bearing(a, b))));
                }
            }
        }
        if show.corner && leveled {
            let ends = t.els.iter().map(|e| e.at(0.0)).chain((!t.closed).then(|| t.els.last().map(|e| e.at(1.0))).flatten());
            let mut list: Vec<(P2, &f64)> = ends.zip(&t.z).filter(|(p, z)| near(*p) && !z.is_nan()).collect();
            // eşyükselti eğrisinin kotu her köşesinde tekrarlanmaz
            if list.len() > FLAT && t.z.iter().all(|z| *z == t.z[0]) {
                list = vec![list[list.len() / 2]];
            }
            out.extend(list.into_iter().map(|(at, z)| Tag { id: Some(id), shown: Shown::Corner, at, turn: 0.0, text: format!("{z:.2}") }));
        }
    }
    /// Seçilen nesnelerin açık etiketlerini bağlı yazı olarak çizime ekler.
    pub fn write_tags(&mut self, show: &Tags, ids: &[u32], height: f64, layer: &str) -> Result<Vec<u32>, Fault> {
        if !(height > 0.0 && height < 1e6) {
            return Err(Fault::Invalid);
        }
        let style =
            |target, form: &str, d| LabelStyle { target, form: form.into(), height, layer: layer.into(), d, ..LabelStyle::default() };
        let point: Vec<&str> =
            [(show.name, "{ad}"), (show.level, "{kot:2}"), (show.code, "{kod}")].into_iter().filter(|s| s.0).map(|s| s.1).collect();
        let mut made: Vec<(Entity, Link)> = vec![];
        for &id in ids {
            if !self.alive(id) {
                continue;
            }
            let e = self.entity(id)?;
            let mut add = |s: LabelStyle, name: Option<(u32, String)>| {
                // adsız stil: etiketin biçimi bağında durur
                made.extend(self.labels_of(&s, &e, id, name).into_iter().map(|(e, l)| (e, Link { style: None, ..l })));
            };
            if e.kind == Kind::Point {
                if !point.is_empty() {
                    add(style(Target::Point, &point.join(" "), [0.6, 0.4]), None);
                }
                continue;
            }
            let edge = [(show.length, "{uzunluk:2}"), (show.bearing, "{semt:4}")].into_iter().filter(|s| s.0).map(|s| s.1);
            let edge = edge.collect::<Vec<_>>().join(" · ");
            if !edge.is_empty() {
                add(style(Target::Edges, &edge, [0.0; 2]), None);
            }
            let Some(t) = crate::ops::to_track(&e) else { continue };
            if show.corner && t.z.iter().any(|z| *z != 0.0 && !z.is_nan()) {
                let n = t.els.len() + usize::from(!t.closed);
                let mut like = crate::text([0.0; 3], height, 0.0, "", [0, 0]);
                like.layer = Some(layer.to_owned()).filter(|l| !l.is_empty()).or_else(|| e.layer.clone());
                let list = (0..n).filter_map(|k| {
                    let l = Link::new(id, Shows::Corner(k), 2);
                    Some((crate::link::derive(&like, &l, &e, None, [0.6, 0.4], &self.outside)?, l))
                });
                made.extend(list.collect::<Vec<_>>());
            }
            if (show.area_name || show.area) && t.closed && e.kind != Kind::Circle {
                let own = own_name(&e);
                let text = if own.is_none() && show.area_name { self.title_in(&t) } else { None };
                // nesneye yazılmış ad kalıba, yazıdan gelen ad bağa girer
                let name = match (&own, &text) {
                    (Some(s), _) if show.area_name => s.replace(['{', '}'], ""),
                    (None, Some(_)) => "{ad}".into(),
                    _ => String::new(),
                };
                let area = if show.area { "{alan:2} m²" } else { "" };
                let form = [&name[..], area].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
                if !form.is_empty() {
                    let s = style(Target::Area, &form, [0.0; 2]);
                    made.extend(self.labels_of(&s, &e, id, text).into_iter().map(|(e, l)| (e, Link { style: None, ..l })));
                }
            }
        }
        if made.is_empty() {
            return Err(Fault::Nothing);
        }
        self.commit_labels(made)
    }
}
/// Nesnenin kutusu bundan küçükse etiketi sığmaz.
fn large(index: &Index, id: u32, most: f64) -> bool {
    let b = index.get(id);
    (b[2] - b[0]).max(b[3] - b[1]) >= most
}
/// Etiketin ekrandaki kutusu, piksel (y yukarı); arayüzdeki yerleşimle aynıdır (`ui/tags.ts`).
fn on_screen(t: &Tag, v: &View) -> Box4 {
    let (x, y) = ((t.at[0] - v.seen[0]) / v.pixel, (t.at[1] - v.seen[1]) / v.pixel);
    let (w, s) = (t.text.chars().count() as f64 * LETTER * v.size, v.size);
    let [dx, dy] = aside(t.shown, w, s);
    let (c, k) = (cos(t.turn), sin(t.turn));
    let (cx, cy) = (x + dx * c - dy * k, y + dx * k + dy * c);
    let (hw, hh) = ((w * c.abs() + s * k.abs()) / 2.0, (w * k.abs() + s * c.abs()) / 2.0);
    [cx - hw, cy - hh, cx + hw, cy + hh]
}
/// Yazının ortasının bağlandığı noktaya uzaklığı, kendi yönünde.
fn aside(shown: Shown, w: f64, s: f64) -> P2 {
    match shown {
        Shown::Name | Shown::Corner => [0.0, ASIDE * s],
        Shown::Level | Shown::Area | Shown::Triangle => [0.0, -ASIDE * s],
        Shown::Code => [w / 2.0 + 0.8 * s, 0.0],
        Shown::Length => [0.0, 0.8 * s],
        Shown::Bearing => [0.0, -0.8 * s],
        Shown::AreaName => [0.0, 0.2 * s],
    }
}
