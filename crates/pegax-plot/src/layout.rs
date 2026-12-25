//! Pafta: kâğıt, pencereleri (plan ya da boy kesit), yazıları, anteti; pafta setinin içindekileri.

use crate::pdf::{Geo, Label, Page, Pdf, P};
use crate::plan::{content, coordinates, Backdrop, Layered, Place, BAND};
use crate::section::{self, Profile};
use crate::sheet::{self, scale_text, Paper, Pen, Settings, Tone, Words};
use crate::Sheet;
use serde::{Deserialize, Serialize};

/// Sayfa ayarı: adla saklanır, paftalara bağlanır.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Setup {
    pub name: String,
    pub paper: Paper,
    pub landscape: bool,
    pub tone: Tone,
    /// çizimde kalınlığı yazılmamış çizgi, mm
    pub line_width: f64,
    pub pens: Vec<Pen>,
    /// antet ve çerçeve
    pub frame: bool,
}
impl Default for Setup {
    fn default() -> Self {
        Setup { name: String::new(), paper: Paper::A3, landscape: true, tone: Tone::Color, line_width: 0.13, pens: vec![], frame: true }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum View {
    #[default]
    Plan,
    /// yolun `from`–`to` istasyonları arası boy kesiti (kesintisiz istasyon)
    Profile { from: f64, to: f64 },
}

/// Pafta penceresi.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Port {
    pub name: String,
    /// kâğıttaki köşeleri, mm, sol alttan; en az üç
    pub frame: Vec<P>,
    pub view: View,
    pub center: P,
    pub scale: f64,
    /// kâğıdın sağının yöneldiği doğrultu, derece
    pub rot: f64,
    /// ölçeği ve yeri yanlışlıkla değişmez
    pub locked: bool,
    /// kapalı katmanlar
    pub hidden: Vec<String>,
    /// koordinat kareleri
    pub grid: bool,
    pub border: bool,
    pub point_labels: bool,
    /// arazi sonuçları ve yol
    pub terrain: bool,
}
impl Default for Port {
    fn default() -> Self {
        Port {
            name: String::new(),
            frame: vec![],
            view: View::Plan,
            center: [0.0; 2],
            scale: 1000.0,
            rot: 0.0,
            locked: false,
            hidden: vec![],
            grid: false,
            border: true,
            point_labels: false,
            terrain: true,
        }
    }
}
impl Port {
    /// Kâğıttaki kutusu.
    pub fn window(&self) -> [f64; 4] {
        self.frame.iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, p| {
            [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]
        })
    }
    /// Gösterdiği alan; ortası pencere kutusunun ortasıdır.
    pub fn sheet(&self) -> Sheet {
        let [x0, y0, x1, y1] = self.window();
        Sheet { name: self.name.clone(), center: self.center, rot: self.rot, window: [x1 - x0, y1 - y0], scale: self.scale }
    }
    fn place(&self) -> Place {
        let [x0, y0, x1, y1] = self.window();
        Place::centered(&self.sheet(), [(x0 + x1) / 2.0, (y0 + y1) / 2.0])
    }
    pub fn is_valid(&self) -> bool {
        let [x0, y0, x1, y1] = self.window();
        self.frame.len() >= 3
            && self.frame.len() <= 1000
            && self.frame.iter().flatten().all(|v| v.is_finite() && v.abs() < 1e5)
            && x1 - x0 > 1.0
            && y1 - y0 > 1.0
            && self.center.iter().chain([&self.rot]).all(|v| v.is_finite())
            && (1.0..=1e6).contains(&self.scale)
            && match self.view {
                View::Plan => true,
                View::Profile { from, to } => from.is_finite() && to.is_finite() && from < to,
            }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Text {
    pub p: P,
    pub text: String,
    /// büyük harf yüksekliği, mm
    pub h: f64,
    pub rot: f64,
}

/// Ulusal bölümlemedeki yeri: güney, batı, kuzey, doğu (derece) ve komşularının adı (kuzey, doğu, güney, batı).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tile {
    pub bounds: [f64; 4],
    pub neighbors: [String; 4],
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Layout {
    pub name: String,
    /// boşsa setteki sırası
    #[serde(skip_serializing_if = "String::is_empty")]
    pub number: String,
    pub setup: Setup,
    pub ports: Vec<Port>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub texts: Vec<Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tile: Option<Tile>,
    /// setin içindekiler paftası
    pub contents: bool,
}
impl Layout {
    pub fn is_valid(&self) -> bool {
        self.ports.len() <= 64
            && self.ports.iter().all(Port::is_valid)
            && self.setup.pens.iter().all(Pen::is_valid)
            && (0.0..=5.0).contains(&self.setup.line_width)
            && self.texts.iter().all(|t| t.h > 0.0 && t.h < 1000.0 && t.p.iter().chain([&t.rot]).all(|v| v.is_finite()))
    }
    /// Projenin pafta ayarlarının (antet) bu paftadaki hali.
    pub fn settings(&self, base: &Settings) -> Settings {
        let s = &self.setup;
        Settings {
            paper: s.paper,
            landscape: s.landscape,
            tone: s.tone,
            black: false,
            line_width: s.line_width,
            pens: s.pens.clone(),
            ..base.clone()
        }
    }
    /// Antete yazılan ölçek: plan pencerelerinin en büyüğününki.
    pub fn scale(&self) -> Option<f64> {
        let area = |p: &Port| {
            let [x0, y0, x1, y1] = p.window();
            (x1 - x0) * (y1 - y0)
        };
        self.ports.iter().filter(|p| p.view == View::Plan).max_by(|a, b| area(a).total_cmp(&area(b))).map(|p| p.scale)
    }
}
/// Setteki numarası.
pub fn number(list: &[Layout], i: usize) -> String {
    match list[i].number.trim() {
        "" => (i + 1).to_string(),
        n => n.to_owned(),
    }
}

/// `{PAFTA_NO}` gibi alanlar değeriyle değişir; tanınmayan olduğu gibi kalır.
pub fn fill(text: &str, value: &dyn Fn(&str) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('{') {
        out += before;
        match after.split_once('}').and_then(|(k, r)| Some((value(k.trim())?, r))) {
            Some((v, r)) => {
                out += &v;
                rest = r;
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out + rest
}

/// Pencerenin çizilecekleri, kendi ölçeğindeki halleriyle.
#[derive(Default)]
pub struct Feed<'a> {
    pub parts: Vec<Layered<'a>>,
    /// altlık görüntüler: kâğıttan bağımsız yerleri (sol üst, sağ üst, sol alt köşe, dünya)
    pub pictures: Vec<Picture<'a>>,
    pub map: Option<Backdrop>,
    /// boy kesitin verisi ve istasyonun yazılışı
    pub profile: Option<(&'a Profile, &'a dyn Fn(f64) -> String)>,
    /// pencerenin köşelerinin (sol alt, sol üst, sağ üst, sağ alt) enlem ve boylamı, sistemi
    pub geo: Option<([P; 4], i32, String)>,
}
pub struct Picture<'a> {
    pub jpeg: &'a [u8],
    /// sol üst, sağ üst, sol alt köşe, dünya
    pub corners: [P; 3],
    /// görünen alan, dünya; boşsa hepsi
    pub clip: &'a [P],
    /// `clip`'in içi gizlenir
    pub inverse: bool,
    /// yüzde
    pub alpha: u8,
}

/// Paftayı yeni sayfa olarak çizer. `feeds`, pencerelerin sırasındadır.
pub fn draw(pdf: &mut Pdf, list: &[Layout], i: usize, base: &Settings, w: &Words, feeds: Vec<Feed>) {
    let l = &list[i];
    let s = l.settings(base);
    let scale = l.scale().map_or(String::new(), scale_text);
    let count = list.len().to_string();
    let no = number(list, i);
    let field = |k: &str| {
        Some(match k {
            "PROJE_ADI" => s.project.clone(),
            "PAFTA_NO" => no.clone(),
            "PAFTA_ADI" => l.name.clone(),
            "PAFTA_SAYISI" => count.clone(),
            "OLCEK" => scale.clone(),
            "TARIH" => s.date.clone(),
            "SISTEM" => w.system_name.clone(),
            _ => return None,
        })
    };
    let mut s2 = s.clone();
    for t in [&mut s2.title, &mut s2.owner, &mut s2.drawn, &mut s2.checked, &mut s2.approved] {
        *t = fill(t, &field);
    }
    // resimler sayfadan önce dosyaya girer
    let mut feeds = feeds;
    let maps: Vec<_> = feeds.iter_mut().map(|f| f.map.take().and_then(|m| Some((pdf.image(m.jpeg)?, m.credit)))).collect();
    let pictures: Vec<Vec<Option<usize>>> = feeds.iter().map(|f| f.pictures.iter().map(|p| pdf.image(p.jpeg.to_vec())).collect()).collect();
    pdf.page(s.size(), |p| {
        for ((port, feed), (map, images)) in l.ports.iter().zip(&feeds).zip(maps.iter().zip(&pictures)) {
            window(p, &s, w, port, feed, map.as_ref(), images);
        }
        if l.contents {
            contents(p, &s, w, list);
        }
        if let Some(t) = &l.tile {
            tile(p, &l.ports, t);
        }
        for t in &l.texts {
            p.ink(0);
            for (k, line) in fill(&t.text, &field).lines().enumerate() {
                let (sin, cos) = crate::pdf::turn(t.rot);
                let d = 1.6 * t.h * k as f64;
                p.text([t.p[0] + d * sin, t.p[1] - d * cos], line, Label::new(t.h).turn(t.rot));
            }
        }
        if l.setup.frame {
            sheet::frame(p, &s2, w, &l.name, &scale, &format!("{no} / {count}"));
        }
    });
    pdf.mark(&[&no[..], l.name.trim()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(" — "), 0);
    for (port, feed) in l.ports.iter().zip(feeds) {
        if !port.name.trim().is_empty() {
            pdf.mark(port.name.trim(), 1);
        }
        if let Some((corners, epsg, wkt)) = feed.geo.filter(|_| port.view == View::Plan) {
            pdf.locate(Geo { window: port.window(), corners, epsg, wkt });
        }
    }
}

fn window(p: &mut Page, base: &Settings, w: &Words, port: &Port, feed: &Feed, map: Option<&(usize, String)>, images: &[Option<usize>]) {
    let s = Settings { scale: port.scale, point_labels: port.point_labels, ..base.clone() };
    if let (View::Profile { from, to }, Some((d, shown))) = (port.view, &feed.profile) {
        section::window(p, port.window(), &Settings { profile_scale: port.scale, ..s }, w, d, shown, [from, to]);
        return;
    }
    let v = port.place();
    if let Some((i, credit)) = map {
        p.inside(&port.frame, |p| p.image(*i, v.window));
        p.ink(0);
        p.text([v.window[0] + 1.5, v.window[1] + 1.5], credit, Label::new(1.5));
    }
    p.inside(&port.frame, |p| {
        for (pic, i) in feed.pictures.iter().zip(images) {
            let Some(i) = i else { continue };
            let [o, x, y] = pic.corners.map(|q| v.at(q[0], q[1]));
            let clip: Vec<P> = pic.clip.iter().map(|q| v.at(q[0], q[1])).collect();
            p.fade(pic.alpha.clamp(1, 100));
            if clip.len() > 2 && pic.inverse {
                p.outside(&clip, |p| p.picture(*i, o, x, y));
            } else if clip.len() > 2 {
                p.inside(&clip, |p| p.picture(*i, o, x, y));
            } else {
                p.picture(*i, o, x, y);
            }
            p.fade(100);
        }
        feed.parts.iter().for_each(|l| content(p, &v, &s, w, l));
    });
    if port.grid {
        coordinates(p, &v, port.scale);
    }
    if port.border {
        p.pen(0, 0.35);
        let mut q = port.frame.clone();
        q.push(q[0]);
        p.line(&q);
    }
    if port.grid || port.border {
        let [_, _, x1, y1] = v.window;
        if v.window[2] - v.window[0] > 40.0 && v.window[3] - v.window[1] > 40.0 {
            sheet::north(p, [x1 - 9.0, y1 - 14.0], -port.rot, &w.north);
            sheet::scale_bar(p, [x1 - 18.0, y1 - 3.0], port.scale, w);
        }
    }
}

/// Bölümleme paftasının köşe koordinatları ve komşularının adları; pencere, ilk penceredir.
fn tile(p: &mut Page, ports: &[Port], t: &Tile) {
    let Some(port) = ports.first().filter(|p| p.frame.len() == 4) else { return };
    let [x0, y0, x1, y1] = port.window();
    let mid = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
    let [south, west, north, east] = t.bounds.map(crate::index::dms);
    p.ink(0);
    let out = BAND + 1.5;
    for (q, name, turn) in [
        ([mid[0], y1 + out], &t.neighbors[0], 0.0),
        ([x1 + out, mid[1]], &t.neighbors[1], 90.0),
        ([mid[0], y0 - out], &t.neighbors[2], 0.0),
        ([x0 - out, mid[1]], &t.neighbors[3], 90.0),
    ] {
        p.text(q, name, Label::new(2.0).at(0.5, 0.5).turn(turn));
    }
    // köşeler sol alttan saat yönünün tersine
    for (k, (lat, lon)) in [(&south, &west), (&south, &east), (&north, &east), (&north, &west)].into_iter().enumerate() {
        let q = port.frame[k];
        let (right, top) = (k == 1 || k == 2, k > 1);
        let (ax, dy) = (if right { 0.0 } else { 1.0 }, if top { 3.2 } else { -5.0 });
        let x = q[0] + if right { 1.0 } else { -1.0 };
        p.text([x, q[1] + dy], lat, Label::new(1.5).at(ax, 0.0));
        p.text([x, q[1] + dy - 2.4], lon, Label::new(1.5).at(ax, 0.0));
    }
}

/// Setteki paftaların listesi; bir sütuna sığmazsa yanına yeni sütun açılır.
fn contents(p: &mut Page, s: &Settings, w: &Words, list: &[Layout]) {
    let [x0, y0, x1, y1] = sheet::room(s);
    let (x0, x1, top, low) = (x0 + 6.0, x1 - 6.0, y1 - 16.0, y0 + 6.0);
    let n = list.len();
    let most = ((x1 - x0) / 85.0).floor().max(1.0);
    // satır, bütün liste sığana dek küçülür
    let mut row = 7.0f64;
    let columns = loop {
        let per = ((top - low) / row).floor().max(1.0);
        let c = (n as f64 / per).ceil().max(1.0);
        if c <= most || row < 2.0 {
            break c;
        }
        row -= 0.25;
    };
    let per = ((top - low) / row).floor().max(1.0) as usize;
    let wide = ((x1 - x0) / columns).min(180.0);
    p.ink(0);
    p.text([x0, y1 - 9.0], &w.key, Label::new(4.0));
    p.pen(0, 0.13);
    for i in 0..n {
        let (c, r) = ((i / per) as f64, (i % per) as f64);
        let (x, y) = (x0 + c * wide, top - (r + 1.0) * row);
        let right = x + wide - 4.0;
        let h = row * 0.33;
        let at = |v: f64| [v, y + (row - h) / 2.0];
        p.fit(at(x + 1.0), &number(list, i), Label::new(h), wide * 0.14);
        p.fit(at(x + wide * 0.17), list[i].name.trim(), Label::new(h), wide * 0.52);
        let scale = list[i].scale().map_or(String::new(), scale_text);
        p.fit(at(right - wide * 0.1), &scale, Label::new(h).at(1.0, 0.0), wide * 0.16);
        p.fit(at(right - 1.0), &format!("{:?}", list[i].setup.paper), Label::new(h).at(1.0, 0.0), wide * 0.1);
        p.line(&[[x, y], [right, y]]);
    }
}
