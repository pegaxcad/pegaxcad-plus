//! En kesit şablonu: başlık, alan kutusu, çizim, bantlar ve antet. Çizim bir kez, kâğıt ölçüsünde (mm) [`Mark`] listesine
//! yapılır; PDF, DWG ve ekrandaki önizleme aynı listedendir. Şablon yalnız görünümü belirler, sayılar [`Cross`]'tan gelir.

use crate::font::Font;
use crate::pdf::{Label, Page, Pdf, P};
use crate::section::Cross;
use crate::sheet::{scale_text, Paper, Settings, Words};
use pegax_geom::math::{cos, sin};
use serde::{Deserialize, Serialize};

const FOOT: f64 = 0.3048;

/// Şablonun hangi kesitler için olduğu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Road,
    /// kanal hendeği
    Sewer,
}

/// Kesitin altındaki çizelgenin bir satırı.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Band {
    pub title: String,
    /// yazılacak metin; `{ZEMIN_KOTU}` gibi değişkenler noktanın değeriyle dolar
    pub value: String,
    /// "0.00": ondalık sayısı; başındaki "+" artının da yazılmasını sağlar
    pub format: String,
    pub feet: bool,
    /// yazı yüksekliği, mm
    pub text: f64,
    pub vertical: bool,
    /// satır yüksekliği, mm
    pub height: f64,
    /// DWG'ye yazılırken katmanı
    pub layer: String,
    /// proje kırık noktaları
    pub breaks: bool,
    /// şev topuğu ve şev üstü
    pub toes: bool,
    /// zemin kırık noktaları
    pub ground: bool,
    /// her … m'de bir
    pub every: Option<f64>,
}
impl Default for Band {
    fn default() -> Self {
        Band {
            title: String::new(),
            value: String::new(),
            format: "0.00".into(),
            feet: false,
            text: 2.0,
            vertical: true,
            height: 11.0,
            layer: "KESIT_BANT".into(),
            breaks: true,
            toes: true,
            ground: false,
            every: None,
        }
    }
}

/// DWG'den alınan antet: çizgileri ve yazıları, sol altı 0,0, mm.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub size: [f64; 2],
    pub lines: Vec<Vec<P>>,
    /// yeri, yazı, yükseklik, açı
    pub texts: Vec<(P, String, f64, f64)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Template {
    pub name: String,
    pub kind: Kind,
    /// her kaydedişte artar
    pub version: u32,
    pub paper: Paper,
    pub landscape: bool,
    /// 1/ölçek
    pub scale: f64,
    pub title: String,
    pub note: String,
    /// alan kutusunun satırları
    pub boxes: Vec<String>,
    pub ground: bool,
    pub design: bool,
    /// kazı ve dolgu alanının boyanması
    pub hatch: bool,
    /// eğim etiketleri
    pub slopes: bool,
    pub bands: Vec<Band>,
    /// programın anteti yerine
    pub block: Option<Block>,
    /// kilometre "0+00" (100 ft)
    pub feet: bool,
    /// "," ya da "."
    pub decimal: String,
}
impl Default for Template {
    fn default() -> Self {
        Template {
            name: String::new(),
            kind: Kind::Road,
            version: 0,
            paper: Paper::A3,
            landscape: true,
            scale: 100.0,
            title: String::new(),
            note: String::new(),
            boxes: vec![],
            ground: true,
            design: true,
            hatch: true,
            slopes: true,
            bands: vec![],
            block: None,
            feet: false,
            decimal: ".".into(),
        }
    }
}
impl Template {
    pub fn valid(&self) -> bool {
        let band = |b: &Band| {
            (0.5..=20.0).contains(&b.text)
                && (2.0..=100.0).contains(&b.height)
                && b.every.is_none_or(|e| (0.1..=1000.0).contains(&e))
                && digits(&b.format).is_some()
        };
        (1.0..=1e5).contains(&self.scale)
            && self.bands.len() <= 40
            && self.boxes.len() <= 20
            && self.bands.iter().all(band)
            && self.block.as_ref().is_none_or(|b| b.size.iter().all(|v| *v > 0.0 && *v < 2000.0))
    }
    /// Şablonun kâğıdıyla ayarlar.
    fn sheet(&self, s: &Settings) -> Settings {
        Settings { paper: self.paper, landscape: self.landscape, cross_scale: self.scale, ..s.clone() }
    }
    /// 1 m kaç mm.
    fn k(&self) -> f64 {
        1000.0 / self.scale
    }
}

/// "0.00" → (2, artı yazılır mı)
fn digits(f: &str) -> Option<(usize, bool)> {
    let (rest, plus) = f.strip_prefix('+').map_or((f, false), |r| (r, true));
    let n = match rest.strip_prefix('0')? {
        "" => 0,
        r => r.strip_prefix(['.', ',']).filter(|z| !z.is_empty() && z.bytes().all(|b| b == b'0'))?.len(),
    };
    (n <= 6).then_some((n, plus))
}

/// Çizilen şey; ölçüler mm, y yukarı.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Mark {
    Line {
        points: Vec<P>,
        width: f64,
        color: u32,
        dash: Vec<f64>,
        layer: String,
    },
    Area {
        points: Vec<P>,
        color: u32,
        layer: String,
    },
    /// `h` büyük harf yüksekliği; hizalama [`Label`]'daki gibi
    Text {
        at: P,
        text: String,
        h: f64,
        rot: f64,
        align: P,
        color: u32,
        layer: String,
    },
}

const GROUND: &str = "KESIT_ZEMIN";
const DESIGN: &str = "KESIT_PROJE";
const HATCH: &str = "KESIT_TARAMA";
const TEXT: &str = "KESIT_YAZI";
const FRAME: &str = "KESIT_CERCEVE";
/// kâğıt üstündeki renkler: tasarımdaki önizlemenin
const GREY: u32 = 0x55_5555;
const EARTH: u32 = 0x5a_6470;
const FILL: u32 = 0xdc_e7fb;
const CUT: u32 = 0xfb_e6c8;
const LEAD: u32 = 0x9a_a3ad;

/// Bant başlığının eni.
const CAPTION: f64 = 31.0;
/// Bantta çizimin iki yanındaki pay.
const SIDE: f64 = 4.0;
/// Zeminin şev uçlarından öte görünen boyu.
const BEYOND: f64 = 10.0;
/// Kesitin üstündeki başlık ve alan kutusu.
const HEAD: f64 = 21.0;
/// Karşılaştırma düzlemiyle bantlar arası.
const DATUM: f64 = 8.0;
const BOX: f64 = 55.0;
const LINE: f64 = 5.6;
const GAP: f64 = 6.0;
/// Antet.
const STRIP: [f64; 2] = [218.0, 19.4];
const EDGE: f64 = 8.0;
const LEFT: f64 = 20.0;

/// Kesitin kâğıttaki ölçüleri.
#[derive(Clone, Copy, Debug)]
struct Cell {
    x: [f64; 2],
    /// karşılaştırma düzlemi, m
    low: f64,
    /// düzlemin üstünde kalan boy, mm
    h: f64,
}

/// Çizginin `a`–`b` arası; NaN'la bölünür.
fn window(l: &[[f64; 2]], a: f64, b: f64) -> Vec<Vec<[f64; 2]>> {
    let mut out: Vec<Vec<[f64; 2]>> = vec![];
    let mut open = false;
    for s in l.windows(2) {
        let (p, q) = (s[0], s[1]);
        if p[1].is_nan() || q[1].is_nan() || q[0] < a || p[0] > b {
            open = false;
            continue;
        }
        let at = |x: f64| if q[0] > p[0] { [x, p[1] + (q[1] - p[1]) * (x - p[0]) / (q[0] - p[0])] } else { p };
        let (u, v) = (if p[0] < a { at(a) } else { p }, if q[0] > b { at(b) } else { q });
        if !open {
            out.push(vec![u]);
        }
        out.last_mut().expect("az önce açıldı").push(v);
        open = true;
    }
    out
}

/// Çizginin `d`'deki kotu; düşey kenarda alttaki. Dışında NaN.
fn height(l: &[[f64; 2]], d: f64) -> f64 {
    let near = l.iter().filter(|p| (p[0] - d).abs() < 1e-9 && !p[1].is_nan()).map(|p| p[1]).reduce(f64::min);
    near.unwrap_or_else(|| crate::section::value(l, d))
}

/// `m`'yi içeren parçanın doğrusu: `a` ve `b`'deki değerleri. Düşey kenarlarda soldan ve sağdan limit ayrılır.
fn ends(l: &[[f64; 2]], m: f64, a: f64, b: f64) -> Option<[f64; 2]> {
    let s = l.windows(2).find(|s| s[0][0] < m && m < s[1][0] && !s[0][1].is_nan() && !s[1][1].is_nan())?;
    let at = |x: f64| s[0][1] + (s[1][1] - s[0][1]) * (x - s[0][0]) / (s[1][0] - s[0][0]);
    Some([at(a), at(b)])
}

/// Süren alan: kazı mı, vardığı yer, alt ve üst kenarı.
type Strip = (bool, f64, [Vec<[f64; 2]>; 2]);

/// Kazı (`true`) ve dolgu çokgenleri: proje ile sıyrılmış zemin (sıyrılmayan yerde zemin) arasında, kesişimlerinde bölünmüş.
pub fn regions(c: &Cross) -> Vec<(bool, Vec<[f64; 2]>)> {
    let mut xs: Vec<f64> = [&c.design, &c.ground, &c.stripped].into_iter().flatten().map(|p| p[0]).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    // alt kenar soldan sağa, üst kenar soldan sağa
    let mut open: Option<Strip> = None;
    let mut out = vec![];
    let mut close = |o: &mut Option<Strip>| {
        if let Some((cut, _, [mut low, high])) = o.take() {
            low.extend(high.into_iter().rev());
            low.dedup();
            out.push((cut, low));
        }
    };
    for w in xs.windows(2) {
        let (a, b) = (w[0], w[1]);
        let m = (a + b) / 2.0;
        let (Some(d), Some(g)) = (ends(&c.design, m, a, b), ends(&c.stripped, m, a, b).or_else(|| ends(&c.ground, m, a, b))) else {
            close(&mut open);
            continue;
        };
        let (u, v) = (d[0] - g[0], d[1] - g[1]);
        let mut cuts = vec![(a, d[0], g[0])];
        if u * v < 0.0 {
            let t = u / (u - v);
            let z = d[0] + (d[1] - d[0]) * t;
            cuts.push((a + (b - a) * t, z, z));
        }
        cuts.push((b, d[1], g[1]));
        for s in cuts.windows(2) {
            let sum = (s[0].1 - s[0].2) + (s[1].1 - s[1].2);
            if sum.abs() < 1e-9 {
                close(&mut open);
                continue;
            }
            let cut = sum < 0.0;
            if open.as_ref().is_some_and(|o| o.0 != cut || o.1 != s[0].0) {
                close(&mut open);
            }
            let o = open.get_or_insert_with(|| (cut, 0.0, [vec![], vec![]]));
            o.1 = s[1].0;
            for p in s {
                let (low, high) = if cut { (p.1, p.2) } else { (p.2, p.1) };
                o.2[0].push([p.0, low]);
                o.2[1].push([p.0, high]);
            }
        }
    }
    close(&mut open);
    out
}

/// Metindeki `{AD}` ve `{AD:0.0}` yerlerini doldurur; tanınmayan olduğu gibi kalır.
fn fill(text: &str, mut value: impl FnMut(&str, Option<&str>) -> Option<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(i) = rest.find('{') {
        out += &rest[..i];
        rest = &rest[i..];
        let Some(j) = rest.find('}') else { break };
        let inner = &rest[1..j];
        let (name, format) = inner.split_once(':').map_or((inner, None), |(n, f)| (n, Some(f)));
        out += &value(name.trim(), format).unwrap_or_else(|| rest[..=j].to_string());
        rest = &rest[j + 1..];
    }
    out + rest
}

/// Kesitte ve bantta kullanılabilen değişkenler; `pegax_plot::template`'in sözlüğü.
pub const VARIABLES: [&str; 17] = [
    "KM",
    "KAZI_ALANI",
    "DOLGU_ALANI",
    "SIYIRMA_ALANI",
    "EKSEN_KOTU",
    "KD",
    "EKSEN_MESAFESI",
    "ZEMIN_KOTU",
    "PROJE_KOTU",
    "KOT_FARKI",
    "OLCEK",
    "HAT",
    "CAP",
    "AKAR_KOTU",
    "HENDEK_DERINLIGI",
    "HENDEK_GENISLIGI",
    "KUM_ALANI",
];
/// Antette kullanılabilenler.
pub const TITLES: [&str; 10] =
    ["PROJE_ADI", "PAFTA_ADI", "KESIT_ARALIGI", "PAFTA_NO", "OLCEK", "TARIH", "CIZEN", "KONTROL", "ONAY", "IDARE"];

/// Çizim kalemi: listeye mm olarak ekler.
struct Pen<'a> {
    t: &'a Template,
    w: Words,
    font: &'a Font,
    out: Vec<Mark>,
}
impl Pen<'_> {
    fn line(&mut self, points: Vec<P>, width: f64, color: u32, dash: &[f64], layer: &str) {
        if points.len() > 1 {
            self.out.push(Mark::Line { points, width, color, dash: dash.to_vec(), layer: layer.into() });
        }
    }
    fn rect(&mut self, [x0, y0, x1, y1]: [f64; 4], width: f64, layer: &str) {
        self.line(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1], [x0, y0]], width, 0, &[], layer);
    }
    fn width(&self, s: &str, h: f64) -> f64 {
        self.font.width(s) * h / self.font.cap
    }
    /// `room`: sığmayan yazı küçülür.
    fn text(&mut self, at: P, text: &str, l: Label, color: u32, layer: &str, room: f64) {
        if text.trim().is_empty() {
            return;
        }
        let w = self.width(text, l.h);
        let h = if w > room { l.h * room / w } else { l.h };
        self.out.push(Mark::Text { at, text: text.into(), h, rot: l.rot, align: [l.ax, l.ay], color, layer: layer.into() });
    }
    fn number(&self, v: f64, format: &str) -> Option<String> {
        let (n, plus) = digits(format)?;
        if !v.is_finite() {
            return Some(String::new());
        }
        let s = self.w.num(v, n);
        let zero = !s.contains(|c: char| ('1'..='9').contains(&c));
        Some(if plus && !zero && !s.starts_with('-') { format!("+{s}") } else { s })
    }
    fn km(&self, c: &Cross) -> String {
        if c.stations.is_empty() {
            return c.name.clone();
        }
        let one = |v: &f64| {
            if !self.t.feet {
                let km = self.w.km(*v);
                // tasarımdaki "0+420.00": santim her zaman yazılır
                return if km.contains(&self.w.decimal[..]) { km } else { format!("{km}{}00", self.w.decimal) };
            }
            let h = (v.abs() / FOOT * 100.0).round();
            let sign = if *v < 0.0 && h > 0.0 { "-" } else { "" };
            format!("{sign}{}+{}", (h / 1e4).floor(), &self.w.num(100.0 + (h % 1e4) / 100.0, 2)[1..])
        };
        let mut v: Vec<String> = c.stations.iter().map(one).collect();
        v.dedup();
        v.join(" = ")
    }
    /// Kesitin değişkenleri; `d` verilirse o noktanınkiler de.
    fn value(&self, c: &Cross, low: f64, name: &str, format: &str, feet: bool, d: Option<f64>) -> Option<String> {
        let length = if feet { FOOT } else { 1.0 };
        let (g, z) = (height(&c.ground, d.unwrap_or(0.0)), height(&c.design, d.unwrap_or(0.0)));
        let v = match name {
            "KM" => return Some(self.km(c)),
            "HAT" => return Some(c.name.clone()),
            "OLCEK" => return Some(scale_text(self.t.scale)),
            "KAZI_ALANI" => c.areas[0],
            "DOLGU_ALANI" => c.areas[1],
            "SIYIRMA_ALANI" => c.areas[2],
            "EKSEN_KOTU" => c.axis.unwrap_or_else(|| height(&c.design, 0.0)) / length,
            "KD" => low / length,
            "EKSEN_MESAFESI" => d? / length,
            "ZEMIN_KOTU" => g / length,
            "PROJE_KOTU" => z / length,
            "KOT_FARKI" => (z - g) / length,
            _ => c.extra.iter().find(|e| e.0 == name)?.1,
        };
        self.number(v, format)
    }
}

fn cell(t: &Template, c: &Cross) -> Cell {
    let k = t.k();
    let main = if c.design.is_empty() { &c.ground } else { &c.design };
    let x = main.iter().fold([0f64; 2], |x, p| [x[0].min(p[0]), x[1].max(p[0])]);
    let pad = if c.design.is_empty() { 0.0 } else { BEYOND / k };
    let x = [x[0] - pad, x[1] + pad];
    let pipe = c.pipe.map(|p| [[0.0, p[0] - (p[2] - p[1]) / 2.0], [0.0, p[0] + p[1] + (p[2] - p[1]) / 2.0]]);
    let z = [&c.ground, &c.design, &c.stripped].into_iter().flat_map(|l| window(l, x[0], x[1])).flatten();
    let r = z.chain(pipe.into_iter().flatten()).fold([f64::INFINITY, f64::NEG_INFINITY], |r, p| [r[0].min(p[1]), r[1].max(p[1])]);
    let r = if r[0] <= r[1] { r } else { [0.0; 2] };
    let step = 10.0 / k;
    let low = ((r[0] - step * 0.3) / step).floor() * step;
    Cell { x, low, h: ((r[1] - low) * k + 10.0).max(25.0) }
}
fn table(t: &Template) -> f64 {
    t.bands.iter().map(|b| b.height).sum()
}
/// Alan kutusu başlıktan uzunsa kesiti aşağı iter.
fn head(t: &Template) -> f64 {
    HEAD.max(t.boxes.len() as f64 * LINE + 6.0)
}
fn tall(t: &Template, c: &Cell) -> f64 {
    head(t) + c.h + DATUM + table(t)
}

/// Bantta yazılacak noktalar: eksen, şev uçları, proje ve zemin kırıkları, sabit aralık; yer kalmayan sondakiler atlanır.
fn positions(p: &Pen, c: &Cross, cell: &Cell, b: &Band) -> Vec<(f64, String)> {
    let k = p.t.k();
    let mut want = vec![0.0];
    let ends = [c.design.first(), c.design.last()].into_iter().flatten().map(|q| q[0]);
    if b.toes {
        want.extend(ends.clone());
    }
    if b.breaks {
        want.extend(c.design.iter().map(|q| q[0]).filter(|d| !ends.clone().any(|e| e == *d)));
    }
    if b.ground {
        want.extend(c.ground.iter().filter(|q| !q[1].is_nan()).map(|q| q[0]));
    }
    if let Some(e) = b.every {
        let n = [(cell.x[0] / e).ceil() as i64, (cell.x[1] / e).floor() as i64];
        want.extend((n[0]..=n[1].min(n[0] + 10_000)).map(|i| i as f64 * e));
    }
    let mut kept: Vec<(f64, String, f64)> = vec![];
    for d in want {
        if d < cell.x[0] || d > cell.x[1] {
            continue;
        }
        let s = fill(&b.value, |n, f| p.value(c, cell.low, n, f.unwrap_or(&b.format), b.feet, Some(d)));
        if s.trim().is_empty() {
            continue;
        }
        let w = if b.vertical { b.text * 1.35 } else { p.width(&s, b.text) + 1.0 };
        if kept.iter().all(|q| (q.0 - d).abs() * k >= (w + q.2) / 2.0) {
            kept.push((d, s, w));
        }
    }
    kept.sort_by(|a, b| a.0.total_cmp(&b.0));
    kept.into_iter().map(|q| (q.0, q.1)).collect()
}

/// Eğim etiketleri: aynı eğimle süren kenarlar tek etikettir. Beşte birden dik eğim "1/1.5" (düşey/yatay) yazılır.
fn slopes(p: &mut Pen, c: &Cross, to: impl Fn(P) -> P) {
    let k = p.t.k();
    let mut runs: Vec<(String, P, P)> = vec![];
    for s in c.design.windows(2) {
        let dx = s[1][0] - s[0][0];
        if dx < 1e-6 {
            continue;
        }
        let m = ((s[1][1] - s[0][1]) / dx).abs();
        let trim = |v: f64, n: usize| {
            let t = format!("{v:.n$}");
            let t = t.trim_end_matches('0').trim_end_matches('.').to_string();
            if p.w.decimal == "," {
                t.replace('.', ",")
            } else {
                t
            }
        };
        let text = if m <= 0.2 { format!("%{}", trim(m * 100.0, 2)) } else { format!("1/{}", trim(1.0 / m, 2)) };
        let down = s[1][1] < s[0][1];
        match runs.last_mut() {
            Some(r) if r.0 == text && r.2 == s[0] && (r.2[1] < r.1[1]) == down => r.2 = s[1],
            _ => runs.push((text, s[0], s[1])),
        }
    }
    for (text, a, b) in runs {
        // eksende ayrılan iki yarı ayrı yazılır
        let (a, b) = (to(a), to(b));
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let long = pegax_geom::math::hypot(dx, dy);
        let (w, h) = (p.width(&text, 1.7), 1.7);
        if long < 0.6 * w || k <= 0.0 {
            continue;
        }
        let n = [-dy / long, dx / long];
        let off = 1.0 + n[0].abs() * w / 2.0 + n[1].abs() * h / 2.0;
        let at = [(a[0] + b[0]) / 2.0 + n[0] * off, (a[1] + b[1]) / 2.0 + n[1] * off];
        p.text(at, &text, Label::new(h).at(0.5, 0.5), 0x33_3333, TEXT, f64::MAX);
    }
}

/// Kesiti çizer. `at`: hücrenin sol üstü; `span`: eksenin solunda ve sağında ortak en, mm. Bantların kutularını verir.
fn section(p: &mut Pen, c: &Cross, cell: &Cell, at: P, span: [f64; 2]) -> Vec<[f64; 4]> {
    let t = p.t;
    let k = t.k();
    let x0 = at[0];
    let x1 = x0 + CAPTION + 2.0 * SIDE + span[0] + span[1];
    let axis = x0 + CAPTION + SIDE + span[0];
    let datum = at[1] - head(t) - cell.h;
    let top = datum - DATUM;
    let to = |q: P| [axis + q[0] * k, datum + (q[1] - cell.low) * k];
    // başlık ve alan kutusu
    let words = |p: &Pen, s: &str| fill(s, |n, f| p.value(c, cell.low, n, f.unwrap_or("0.00"), false, None));
    let room = (x1 - x0 - if t.boxes.is_empty() { 0.0 } else { BOX + 3.0 }).max(10.0);
    let (title, note) = (words(p, &t.title), words(p, &t.note));
    p.text([x0 + 1.2, at[1] - 5.0], &title, Label::new(3.4), 0, TEXT, room);
    p.text([x0 + 1.2, at[1] - 10.6], &note, Label::new(2.2), GREY, TEXT, room);
    if !t.boxes.is_empty() {
        let h = t.boxes.len() as f64 * LINE + 3.2;
        p.rect([x1 - BOX, at[1] - h, x1, at[1]], 0.18, FRAME);
        for (i, s) in t.boxes.iter().enumerate() {
            let s = words(p, s);
            p.text([x1 - BOX + 3.0, at[1] - 5.6 - i as f64 * LINE], &s, Label::new(2.2), 0, TEXT, BOX - 6.0);
        }
    }
    // çizim
    if t.hatch {
        for (cut, ring) in regions(c) {
            let points = ring.into_iter().map(to).collect();
            p.out.push(Mark::Area { points, color: if cut { CUT } else { FILL }, layer: HATCH.into() });
        }
    }
    let bands: Vec<_> = t.bands.iter().map(|b| positions(p, c, cell, b)).collect();
    let mut leads: Vec<f64> = bands.iter().flatten().map(|b| b.0).filter(|d| *d != 0.0).collect();
    leads.sort_by(f64::total_cmp);
    leads.dedup();
    for d in leads {
        let z = [height(&c.design, d), height(&c.ground, d)].into_iter().find(|z| !z.is_nan()).unwrap_or(cell.low);
        p.line(vec![[axis + d * k, top], to([d, z])], 0.13, LEAD, &[0.9, 0.9], FRAME);
    }
    let (left, right) = (axis + cell.x[0] * k, axis + cell.x[1] * k);
    p.line(vec![[left, datum], [right, datum]], 0.18, 0, &[], FRAME);
    let kd = p.number(cell.low, "0.00").unwrap_or_default();
    p.text([left + 1.2, datum + 1.2], &format!("K.D. {kd}"), Label::new(1.9), 0, TEXT, f64::MAX);
    if t.ground {
        for l in window(&c.ground, cell.x[0], cell.x[1]) {
            p.line(l.into_iter().map(to).collect(), 0.25, EARTH, &[], GROUND);
        }
        for l in window(&c.stripped, cell.x[0], cell.x[1]) {
            p.line(l.into_iter().map(to).collect(), 0.13, EARTH, &[1.0, 0.6], GROUND);
        }
    }
    if t.design {
        p.line(c.design.iter().copied().map(to).collect(), 0.5, 0, &[], DESIGN);
        if let Some([z, d, outer]) = c.pipe {
            for (r, w) in [(d / 2.0, 0.18), (outer / 2.0, 0.35)] {
                let ring = (0..=48).map(|i| i as f64 * std::f64::consts::PI / 24.0);
                p.line(ring.map(|a| to([r * cos(a), z + d / 2.0 + r * sin(a)])).collect(), w, 0, &[], DESIGN);
            }
        }
    }
    p.line(vec![[axis, top], [axis, datum + cell.h]], 0.18, 0, &[3.0, 1.0, 0.6, 1.0], FRAME);
    if t.slopes {
        slopes(p, c, to);
    }
    // bantlar
    let mut y = top;
    let mut boxes = vec![];
    for (b, list) in t.bands.iter().zip(bands) {
        let low = y - b.height;
        p.rect([x0, low, x1, y], 0.18, FRAME);
        p.text([x0 + 2.5, (y + low) / 2.0], &b.title, Label::new(2.2).at(0.0, 0.5), 0, TEXT, CAPTION - 4.0);
        for (d, s) in list {
            let l = Label::new(b.text).at(0.5, 0.5).turn(if b.vertical { 90.0 } else { 0.0 });
            p.text([axis + d * k, (y + low) / 2.0], &s, l, 0, &b.layer, if b.vertical { b.height - 0.8 } else { f64::MAX });
        }
        boxes.push([x0, low, x1, y]);
        y = low;
    }
    if y < top {
        p.line(vec![[x0 + CAPTION, y], [x0 + CAPTION, top]], 0.18, 0, &[], FRAME);
    }
    boxes
}

fn strip(t: &Template) -> [f64; 2] {
    t.block.as_ref().map_or(STRIP, |b| b.size)
}
/// Antet; `at` sol alt köşesi. `draft`: boş değerin yerinde değişkenin adı durur. `range`: ilk ve son kesit.
fn titles(p: &mut Pen, s: &Settings, at: P, range: &str, sheet: &str, draft: bool) {
    let scale = scale_text(p.t.scale);
    let value = |n: &str, _: Option<&str>| {
        let v = match n {
            "PROJE_ADI" => &s.project,
            "PAFTA_ADI" => &s.title,
            "KESIT_ARALIGI" => range,
            "PAFTA_NO" => sheet,
            "OLCEK" => &scale,
            "TARIH" => &s.date,
            "CIZEN" => &s.drawn,
            "KONTROL" => &s.checked,
            "ONAY" => &s.approved,
            "IDARE" => &s.owner,
            _ => return None,
        };
        (!draft || !v.trim().is_empty()).then(|| v.trim().to_string())
    };
    if let Some(b) = &p.t.block {
        let to = |q: &P| [at[0] + q[0], at[1] + q[1]];
        for l in &b.lines {
            p.line(l.iter().map(to).collect(), 0.18, 0, &[], FRAME);
        }
        for (q, text, h, rot) in &b.texts {
            p.text(to(q), &fill(text, value), Label::new(*h).turn(*rot), 0, TEXT, f64::MAX);
        }
        return;
    }
    let ([w, h], w0) = (STRIP, p.w.clone());
    let x = |px: f64| at[0] + w * px / 700.0;
    let (y0, y1, mid) = (at[1], at[1] + h, at[1] + h / 2.0);
    p.rect([x(0.0), y0, x(700.0), y1], 0.18, FRAME);
    for v in [130.0, 400.0, 540.0] {
        p.line(vec![[x(v), y0], [x(v), y1]], 0.18, 0, &[], FRAME);
    }
    p.line(vec![[x(400.0), mid], [x(700.0), mid]], 0.18, 0, &[], FRAME);
    let mut label = |px: f64, y: f64, s: &str| p.text([x(px), y], s, Label::new(1.9), GREY, TEXT, w * 120.0 / 700.0);
    label(140.0, y1 - 4.6, &w0.project);
    label(410.0, y1 - 4.0, &w0.sheet);
    label(550.0, y1 - 4.0, &w0.scale);
    label(410.0, mid - 4.0, &w0.date);
    label(550.0, mid - 4.0, &format!("{} / {}", w0.drawn, w0.checked));
    let mut put = |px: f64, y: f64, s: &str, room: f64| p.text([x(px), y], &fill(s, value), Label::new(2.2), 0, TEXT, w * room / 700.0);
    put(140.0, y0 + 7.4, "{PROJE_ADI}", 250.0);
    put(140.0, y0 + 2.4, "{KESIT_ARALIGI}", 250.0);
    put(410.0, mid + 1.4, "{PAFTA_NO}", 124.0);
    put(550.0, mid + 1.4, "{OLCEK}", 144.0);
    put(410.0, y0 + 1.4, "{TARIH}", 124.0);
    put(550.0, y0 + 1.4, "{CIZEN} / {KONTROL}", 144.0);
    put(8.0, (y0 + y1) / 2.0 - 1.1, "{IDARE}", 114.0);
}

/// Kesitlerin paftalara dağılışı.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Layout {
    pub pages: usize,
    pub columns: usize,
    /// ilk paftanın sütunlarındaki en çok kesit
    pub rows: usize,
    /// ilk paftadaki kesit
    pub first: usize,
    /// kâğıda sığmayan kesit
    pub large: usize,
}

struct Placing {
    cells: Vec<Cell>,
    span: [f64; 2],
    /// sayfa, sütun, üstten uzaklık
    places: Vec<(usize, usize, f64)>,
    layout: Layout,
}
/// Antetin üstünde kesitlere kalan yer.
fn room(t: &Template, s: &Settings) -> [f64; 4] {
    let [w, h] = t.sheet(s).size();
    [LEFT, EDGE + strip(t)[1], w - EDGE, h - EDGE]
}
fn place(t: &Template, s: &Settings, list: &[Cross]) -> Placing {
    let k = t.k();
    let [x0, y0, x1, y1] = room(t, s);
    let cells: Vec<Cell> = list.iter().map(|c| cell(t, c)).collect();
    let span = cells.iter().fold([0f64; 2], |m, c| [m[0].max(-c.x[0] * k), m[1].max(c.x[1] * k)]);
    let wide = CAPTION + 2.0 * SIDE + span[0] + span[1] + GAP;
    let high = y1 - y0;
    let columns = ((x1 - x0) / wide).floor().max(1.0) as usize;
    let mut out = Placing { cells, span, places: vec![], layout: Layout { columns, ..Default::default() } };
    let (mut page, mut column, mut y) = (0, 0, 0.0);
    let mut row = 0;
    for c in &out.cells {
        let h = tall(t, c) + GAP;
        out.layout.large += (h > high || wide > x1 - x0) as usize;
        if y > 0.0 && y + h > high {
            (column, y, row) = (column + 1, 0.0, 0);
        }
        if column == columns {
            (page, column) = (page + 1, 0);
        }
        out.places.push((page, column, y));
        row += 1;
        if page == 0 {
            out.layout.rows = out.layout.rows.max(row);
            out.layout.first += 1;
        }
        y += h;
    }
    out.layout.pages = out.places.last().map_or(0, |p| p.0 + 1);
    out
}
pub fn layout(t: &Template, s: &Settings, list: &[Cross]) -> Layout {
    place(t, s, list).layout
}

/// Bir paftanın ölçüsü (mm) ve üstündekiler.
pub type Drawn = ([f64; 2], Vec<Mark>);

/// Paftaların çizimi, sayfa sayfa; ölçüsü ve çizilenler.
pub fn sheets(t: &Template, s: &Settings, w: &Words, font: &Font, list: &[Cross]) -> (Vec<Drawn>, Layout) {
    let set = place(t, s, list);
    let size = t.sheet(s).size();
    let [x0, y0, x1, y1] = room(t, s);
    let words = Words { decimal: t.decimal.clone(), ..w.clone() };
    let mut out = vec![];
    let mut next = 0;
    for page in 0..set.layout.pages {
        let mut p = Pen { t, w: words.clone(), font, out: vec![] };
        let from = next;
        while next < list.len() && set.places[next].0 == page {
            let (_, column, y) = set.places[next];
            let x = x0 + GAP / 2.0 + column as f64 * ((x1 - x0) / set.layout.columns as f64);
            section(&mut p, &list[next], &set.cells[next], [x, y1 - GAP / 2.0 - y], set.span);
            next += 1;
        }
        p.rect([x0, EDGE, x1, y1], 0.5, FRAME);
        p.line(vec![[x0, y0], [x1, y0]], 0.18, 0, &[], FRAME);
        let name = |p: &Pen, c: &Cross| if c.stations.is_empty() { c.name.clone() } else { p.km(c) };
        let (a, b) = (name(&p, &list[from]), name(&p, &list[next - 1]));
        let range = if a == b { a } else { format!("{a} – {b}") };
        let at = [x1 - strip(t)[0], EDGE];
        titles(&mut p, s, at, &range, &format!("{} / {}", page + 1, set.layout.pages), false);
        out.push((size, p.out));
    }
    (out, set.layout)
}

/// Düzenleyicinin önizlemesi: tek kesit ve altında antet.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Preview {
    pub size: [f64; 2],
    pub marks: Vec<Mark>,
    /// bantların kutuları: x0, y0, x1, y1
    pub bands: Vec<[f64; 4]>,
}
pub fn preview(t: &Template, s: &Settings, w: &Words, font: &Font, c: &Cross) -> Preview {
    let m = 6.2;
    let one = cell(t, c);
    let mut span = [-one.x[0] * t.k(), one.x[1] * t.k()];
    let titled = strip(t);
    let wide = CAPTION + 2.0 * SIDE + span[0] + span[1];
    // dar kesit antetin enine ortalanır
    let more = (titled[0] - wide).max(0.0) / 2.0;
    span = span.map(|v| v + more);
    let size = [wide + 2.0 * more + 2.0 * m, tall(t, &one) + 7.0 + titled[1] + 2.0 * m];
    let mut p = Pen { t, w: Words { decimal: t.decimal.clone(), ..w.clone() }, font, out: vec![] };
    let bands = section(&mut p, c, &one, [m, size[1] - m], span);
    titles(&mut p, s, [m, m], "", "", true);
    Preview { size, marks: p.out, bands }
}

/// Paftaları PDF'e yazar.
pub fn write(pdf: &mut Pdf, t: &Template, s: &Settings, w: &Words, list: &[Cross]) -> Layout {
    let (pages, layout) = sheets(t, s, w, &pdf.font, list);
    for (size, marks) in pages {
        pdf.page(size, |p| marks.iter().for_each(|m| draw(p, m, s.black)));
    }
    layout
}
fn draw(p: &mut Page, m: &Mark, black: bool) {
    match m {
        Mark::Line { points, width, color, dash, .. } => {
            p.pen(if black { 0 } else { *color }, *width);
            p.dash(dash);
            p.line(points);
            p.dash(&[]);
        }
        Mark::Area { points, color, .. } => {
            // siyah baskıda kazı ve dolgu iki gri
            let grey = if *color == CUT { 0xd9_d9d9 } else { 0xee_eeee };
            p.ink(if black { grey } else { *color });
            p.area(points);
        }
        Mark::Text { at, text, h, rot, align, color, .. } => {
            p.ink(if black { 0 } else { *color });
            p.text(*at, text, Label::new(*h).at(align[0], align[1]).turn(*rot));
        }
    }
}
