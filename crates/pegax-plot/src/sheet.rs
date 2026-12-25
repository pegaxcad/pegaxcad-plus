//! Pafta: kâğıt, çerçeve, antet, ölçek.

use crate::pdf::{Label, Page, P};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Paper {
    A0,
    A1,
    A2,
    #[default]
    A3,
    A4,
}

/// Planın paftalara bölünmesi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Split {
    /// tek pafta, ortası [`Settings::center`]
    #[default]
    One,
    /// çizimi kaplayan, kenarları yuvarlak koordinatta paftalar; boş olan atlanır
    Grid,
    /// yol boyunca dönen paftalar
    Strip,
}

/// Baskının rengi.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    #[default]
    Color,
    Black,
    Gray,
}
/// Çizgi tablosunun satırı; boş koşul aranmaz. İlk uyan satır geçerlidir.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Pen {
    /// çizimdeki renk, `#RRGGBB`
    pub color: String,
    /// katman adı ya da kalıbı (`YOL_*`)
    pub layer: String,
    /// kâğıttaki kalınlık, mm
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// kâğıttaki renk, `#RRGGBB`; boşsa kendisi
    pub ink: String,
}
pub fn hex(s: &str) -> Option<u32> {
    let s = s.strip_prefix('#')?;
    (s.len() == 6).then(|| u32::from_str_radix(s, 16).ok())?
}
/// Ad kalıba uyuyor mu; `*` her şeydir, büyük küçük harf ayrılmaz.
pub fn matches(pattern: &str, name: &str) -> bool {
    let (p, n) = (pattern.trim().to_uppercase(), name.to_uppercase());
    let parts: Vec<&str> = p.split('*').collect();
    let [first, .., last] = parts[..] else { return p == n };
    if n.len() < first.len() + last.len() || !n.starts_with(first) || !n.ends_with(last) {
        return false;
    }
    let mut rest = &n[first.len()..n.len() - last.len()];
    parts[1..parts.len() - 1].iter().all(|m| {
        let at = rest.find(m);
        rest = &rest[at.map_or(rest.len(), |a| a + m.len())..];
        at.is_some()
    })
}

/// Projeyle saklanan pafta ayarları.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub paper: Paper,
    pub landscape: bool,
    /// 1/ölçek
    pub scale: f64,
    pub split: Split,
    /// tek paftanın ortası; yoksa çizimin ortası
    pub center: Option<[f64; 2]>,
    /// koordinat kareleri
    pub grid: bool,
    /// nokta adı ve kotu
    pub point_labels: bool,
    pub black: bool,
    pub tone: Tone,
    /// çizgi kalınlığı ve renk tablosu
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pens: Vec<Pen>,
    /// arazi sonuçları (eşyükselti) ve yolun planı
    pub terrain: bool,
    /// birden çok paftada başa pafta bölümü
    pub key: bool,
    /// çizimde kalınlığı yazılmamış çizgi, mm
    pub line_width: f64,
    /// boy kesitin yatay ve düşey ölçeği
    pub profile_scale: f64,
    pub profile_height: f64,
    pub cross_scale: f64,
    /// en kesit şablonu, bütünüyle: kitaplıktaki değişse de projenin paftası aynı kalır
    #[serde(skip_serializing_if = "Option::is_none")]
    pub template: Option<Box<crate::Template>>,
    /// planda kapalı katmanlar; yoksa penceredeki görünürlük geçerlidir
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<Vec<String>>,
    /// antet
    pub project: String,
    pub title: String,
    pub owner: String,
    pub drawn: String,
    pub checked: String,
    pub approved: String,
    pub date: String,
}
impl Default for Settings {
    fn default() -> Self {
        let none = String::new;
        Settings {
            paper: Paper::A3,
            landscape: true,
            scale: 1000.0,
            split: Split::One,
            center: None,
            grid: true,
            point_labels: false,
            black: false,
            tone: Tone::Color,
            pens: vec![],
            terrain: true,
            key: true,
            line_width: 0.13,
            profile_scale: 1000.0,
            profile_height: 100.0,
            cross_scale: 200.0,
            template: None,
            hidden: None,
            project: none(),
            title: none(),
            owner: none(),
            drawn: none(),
            checked: none(),
            approved: none(),
            date: none(),
        }
    }
}
impl Pen {
    pub fn is_valid(&self) -> bool {
        self.width.is_none_or(|w| (0.0..=10.0).contains(&w)) && [&self.color, &self.ink].iter().all(|c| c.is_empty() || hex(c).is_some())
    }
}
impl Settings {
    /// Katmandaki rengin (ARGB) kâğıttaki rengi ve tablodan gelen kalınlığı, mm.
    pub fn pen(&self, layer: &str, argb: i32) -> (u32, Option<f64>) {
        let c = argb as u32 & 0xff_ffff;
        let own = self
            .pens
            .iter()
            .find(|p| (p.color.is_empty() || hex(&p.color) == Some(c)) && (p.layer.trim().is_empty() || matches(&p.layer, layer)));
        (self.ink_of(own.and_then(|p| hex(&p.ink)).unwrap_or(c)), own.and_then(|p| p.width))
    }
    /// Kâğıttaki renk: beyaz kâğıtta görünmeyecek açık gri ve beyaz siyaha döner.
    pub fn ink_of(&self, c: u32) -> u32 {
        let [r, g, b] = [16, 8, 0].map(|s| c >> s & 0xff);
        if self.black || self.tone == Tone::Black || [r, g, b].iter().all(|v| *v >= 0xdc) {
            return 0;
        }
        if self.tone == Tone::Color {
            return c;
        }
        let y = ((0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64).round() as u32).min(0xb4);
        y << 16 | y << 8 | y
    }
    /// Ölçekler ve kalınlık kullanılabilir mi.
    pub fn valid(&self) -> bool {
        [self.scale, self.profile_scale, self.profile_height, self.cross_scale].iter().all(|s| (1.0..=1e6).contains(s))
            && (0.0..=5.0).contains(&self.line_width)
            && self.pens.iter().all(Pen::is_valid)
            && self.template.as_ref().is_none_or(|t| t.valid())
            && self.center.is_none_or(|c| c.iter().all(|v| v.is_finite()))
    }
    /// Kâğıdın eni ve boyu, mm.
    pub fn size(&self) -> [f64; 2] {
        let (a, b) = match self.paper {
            Paper::A0 => (841.0, 1189.0),
            Paper::A1 => (594.0, 841.0),
            Paper::A2 => (420.0, 594.0),
            Paper::A3 => (297.0, 420.0),
            Paper::A4 => (210.0, 297.0),
        };
        if self.landscape {
            [b, a]
        } else {
            [a, b]
        }
    }
}

/// Paftaya basılan sözcükler; dili arayüzün dilidir.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Words {
    pub project: String,
    pub title: String,
    pub owner: String,
    pub drawn: String,
    pub checked: String,
    pub approved: String,
    pub date: String,
    pub scale: String,
    pub system: String,
    pub sheet: String,
    pub key: String,
    /// kuzey okunun harfi
    pub north: String,
    pub profile: String,
    pub cross: String,
    pub horizontal: String,
    pub vertical: String,
    pub station: String,
    pub ground: String,
    pub design: String,
    /// en kesitteki kot: üstyapının altı
    pub formation: String,
    pub difference: String,
    pub grade: String,
    pub curves: String,
    pub offset: String,
    pub cut: String,
    pub fill: String,
    pub strip: String,
    /// "," ya da "."
    pub decimal: String,
    /// koordinat sisteminin adı (sözcük değil, seçili sistem)
    pub system_name: String,
}
impl Words {
    pub fn num(&self, v: f64, digits: usize) -> String {
        let s = format!("{v:.digits$}");
        // yuvarlanınca sıfır olan eksi sayı
        let s = if s.starts_with('-') && !s.contains(|c: char| ('1'..='9').contains(&c)) { s[1..].to_string() } else { s };
        if self.decimal == "," {
            s.replace('.', ",")
        } else {
            s
        }
    }
    /// 12345.6 → "12+345,60"
    pub fn km(&self, v: f64) -> String {
        let cm = (v.abs() * 100.0).round();
        let sign = if v < 0.0 && cm > 0.0 { "-" } else { "" };
        let (km, rest) = ((cm / 1e5).floor(), cm % 1e5);
        let tail = if rest % 100.0 == 0.0 { format!("{:03}", rest / 100.0) } else { self.num(1000.0 + rest / 100.0, 2)[1..].to_string() };
        format!("{sign}{km}+{tail}")
    }
}
pub fn scale_text(k: f64) -> String {
    format!("1:{}", (k * 100.0).round() / 100.0)
}

/// Sol kenarda dosya payı.
const LEFT: f64 = 20.0;
const EDGE: f64 = 8.0;
/// Antet şeridinin yüksekliği.
const TITLE: f64 = 24.0;

/// Çerçevenin içi, antetin üstü: `[x0, y0, x1, y1]`, mm.
pub fn room(s: &Settings) -> [f64; 4] {
    let [w, h] = s.size();
    [LEFT, EDGE + TITLE, w - EDGE, h - EDGE]
}

/// Çerçeve ve antet. `scales`: antete yazılan ölçek; `name`: paftanın adı; `sheet`: "2 / 8".
pub fn frame(p: &mut Page, s: &Settings, w: &Words, name: &str, scales: &str, sheet: &str) {
    let [x0, y1, x1, top] = room(s);
    let y0 = EDGE;
    p.pen(0, 0.5);
    p.rect([x0, y0, x1, top], false);
    p.line(&[[x0, y1], [x1, y1]]);
    // büyük kâğıtta antet sağa yaslı kalır
    let a = (x1 - 380.0).max(x0);
    let full = x1 - a;
    if a > x0 {
        p.line(&[[a, y0], [a, y1]]);
    }
    p.pen(0, 0.18);
    let at = |f: f64| a + full * f;
    let mid = (y0 + y1) / 2.0;
    let third = TITLE / 3.0;
    let mut cell = |x0: f64, x1: f64, y0: f64, y1: f64, label: &str, value: &str, big: f64| {
        p.rect([x0, y0, x1, y1], false);
        p.ink(0x555555);
        p.fit([x0 + 1.2, y1 - 1.0], label, Label::new(1.4).at(0.0, 1.0), x1 - x0 - 2.4);
        p.ink(0);
        p.fit([x0 + 1.2, y0 + (y1 - y0 - 2.4) / 2.0], value, Label::new(big).at(0.0, 0.5), x1 - x0 - 2.4);
    };
    let title = [s.title.trim(), name].into_iter().filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" — ");
    cell(at(0.0), at(0.2), y0, y1, &w.owner, &s.owner, 3.0);
    cell(at(0.2), at(0.5), mid, y1, &w.project, &s.project, 3.4);
    cell(at(0.2), at(0.5), y0, mid, &w.title, &title, 3.0);
    for (i, (label, v)) in [(&w.drawn, &s.drawn), (&w.checked, &s.checked), (&w.approved, &s.approved)].into_iter().enumerate() {
        let y = y1 - third * i as f64;
        cell(at(0.5), at(0.7), y - third, y, label, v, 2.2);
    }
    cell(at(0.7), at(0.86), mid, y1, &w.scale, scales, 3.0);
    cell(at(0.7), at(0.86), y0, mid, &w.system, &w.system_name, 2.2);
    cell(at(0.86), at(1.0), mid, y1, &w.sheet, sheet, 3.4);
    cell(at(0.86), at(1.0), y0, mid, &w.date, &s.date, 2.6);
}

pub fn north(p: &mut Page, at: P, turn: f64, letter: &str) {
    let (sin, cos) = crate::pdf::turn(turn);
    let q = |x: f64, y: f64| [at[0] + x * cos - y * sin, at[1] + x * sin + y * cos];
    let (tip, tail, l, r) = (q(0.0, 8.0), q(0.0, -3.0), q(-3.0, -6.0), q(3.0, -6.0));
    p.ink(0xffffff);
    p.area(&[tip, l, tail, r]);
    p.ink(0);
    p.area(&[tip, l, tail]);
    p.pen(0, 0.2);
    p.line(&[tip, l, tail, r, tip, tail]);
    p.text(q(0.0, 9.5), letter, Label::new(3.0).at(0.5, 0.0).turn(turn));
}

/// Çizgisel ölçek; sağ üst köşesi `at`. Bölümü 1, 2 ya da 5'in 10 katlarıdır.
pub fn scale_bar(p: &mut Page, at: P, scale: f64, w: &Words) {
    let raw = 12.0 * scale / 1000.0;
    let ten = 10f64.powi(raw.log10().floor() as i32);
    let step = [5.0, 2.0, 1.0].into_iter().map(|k| k * ten).find(|s| *s <= raw * (1.0 + 1e-9)).unwrap_or(ten);
    let mm = step * 1000.0 / scale;
    let x0 = at[0] - 4.0 * mm - 6.0;
    p.ink(0xffffff);
    p.rect([x0 - 4.0, at[1] - 7.0, at[0], at[1]], true);
    p.pen(0, 0.18);
    p.ink(0);
    for i in 0..4 {
        let x = x0 + mm * i as f64;
        p.rect([x, at[1] - 6.0, x + mm, at[1] - 4.8], i % 2 == 0);
        p.rect([x, at[1] - 6.0, x + mm, at[1] - 4.8], false);
    }
    let digits = if step < 1.0 { 1 } else { 0 };
    for i in [0, 2, 4] {
        let unit = if i == 4 { " m" } else { "" };
        p.text([x0 + mm * i as f64, at[1] - 3.6], &format!("{}{unit}", w.num(step * i as f64, digits)), Label::new(1.8).at(0.5, 0.0));
    }
}
