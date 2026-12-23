//! OLE2FRAME (çoğunlukla yapıştırılmış Excel tablosu): AutoCAD'in sakladığı görüntü (`OlePres000` akışındaki Windows meta
//! dosyası, WMF) çizgi, dolgu ve yazıya çevrilir. Görüntü yoksa çerçeve ve ad.
//!
//! Veri: 0x5580, dört köşe (sol üst, sağ üst, sağ alt, sol alt; x, y, z double), başlık, bileşik belge (CFB).

use crate::text::Charset;
use pegax_dxf::Sink;
use pegax_geom::math::{atan2, hypot, to_degrees};
use std::rc::Rc;

/// Görüntüsü okunamayan nesnenin adı (hakemle aynı metin; çizimin içeriğidir, arayüz metni değildir).
const PLACEHOLDER: &str = "OLE nesnesi";

/// Küçük uçlu, sınır denetimli okuma.
#[derive(Clone, Copy)]
struct Le<'a>(&'a [u8]);

impl<'a> Le<'a> {
    fn get<const N: usize>(self, at: usize) -> Option<[u8; N]> {
        self.0.get(at..at.checked_add(N)?)?.try_into().ok()
    }
    fn i16(self, at: usize) -> Option<i32> {
        self.get(at).map(|b| i16::from_le_bytes(b) as i32)
    }
    fn u16(self, at: usize) -> Option<usize> {
        self.get(at).map(|b| u16::from_le_bytes(b) as usize)
    }
    fn i32(self, at: usize) -> Option<i32> {
        self.get(at).map(i32::from_le_bytes)
    }
    fn u32(self, at: usize) -> Option<usize> {
        self.get(at).map(|b| u32::from_le_bytes(b) as usize)
    }
    fn f64(self, at: usize) -> Option<f64> {
        self.get(at).map(f64::from_le_bytes)
    }
}

pub fn write<S: Sink>(data: &[u8], out: &mut S, layer: &str) {
    let c: Option<Vec<f64>> = (0..12).map(|k| Le(data).f64(2 + 8 * k).filter(|v| v.is_finite())).collect();
    let Some(c) = c else { return };
    let (o, u, v) = ([c[0], c[1]], [c[3] - c[0], c[4] - c[1]], [c[9] - c[0], c[10] - c[1]]);
    if hypot(u[0], u[1]) < 1e-9 || hypot(v[0], v[1]) < 1e-9 {
        return;
    }
    let mut w = Frame { out, layer, o, u, v, count: 0 };
    if let Some(wmf) = picture(data) {
        play(&wmf, &mut w);
    }
    if w.count == 0 {
        w.rect([0.0, 0.0, 1.0, 1.0], 0x808080);
        w.text([0.03, 0.5], 0.06, PLACEHOLDER, 0x808080, 0.0, 0);
    }
}

fn picture(data: &[u8]) -> Option<Vec<u8>> {
    let at = memchr::memmem::find(&data[..data.len().min(8192)], b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1")?;
    presentation(&Cfb::open(&data[at..])?.stream("\u{2}OlePres000")?)
}

/// OlePres akışından meta dosya; başka biçimse `None`.
fn presentation(p: &[u8]) -> Option<Vec<u8>> {
    let b = Le(p);
    if p.len() < 40 {
        return None;
    }
    let mut pos = match b.i32(0)? {
        // standart pano biçimi: CF_METAFILEPICT / CF_ENHMETAFILE (o da WMF olarak saklanır)
        -1 | -2 => matches!(b.i32(4)?, 3 | 14 | -1).then_some(8)?,
        name => usize::try_from(name).ok()?.checked_add(4)?, // biçim adı
    };
    let device = b.i32(pos)?;
    pos += device.max(4) as usize;
    pos += 16 + 8; // aspect, lindex, advf, ayrılmış; genişlik, yükseklik (HIMETRIC)
    let size = b.i32(pos)?;
    (size > 18).then(|| p.get(pos + 4..)?.get(..size as usize).map(<[u8]>::to_vec))?
}

// ---------------------------------------------------------------- bileşik belge (CFB)

struct Cfb<'a> {
    d: Le<'a>,
    sector: usize,
    fat: Vec<i32>,
}

impl<'a> Cfb<'a> {
    fn open(data: &'a [u8]) -> Option<Self> {
        let d = Le(data);
        let shift = d.u16(30).filter(|s| (7..=16).contains(s))?;
        let mut c = Cfb { d, sector: 1 << shift, fat: vec![] };
        let n = usize::try_from(d.i32(44)?).ok()?.min(data.len() / c.sector + 1);
        let mut sectors: Vec<i32> = (0..n.min(109)).map(|k| d.i32(76 + 4 * k)).collect::<Option<_>>()?;
        let mut difat = d.i32(68)?;
        for _ in 0..10_000 {
            if sectors.len() >= n || difat < 0 {
                break;
            }
            let o = c.offset(difat);
            for k in 0..(c.sector / 4 - 1).min(n - sectors.len()) {
                sectors.push(d.i32(o + 4 * k)?);
            }
            difat = d.i32(o + c.sector - 4)?;
        }
        for s in sectors {
            let o = c.offset(s);
            // dosya dışındaki FAT kesiminin yeri sıfırla dolar
            let inside = s >= -1 && o + c.sector <= data.len();
            c.fat.extend((0..c.sector / 4).map(|k| if inside { d.i32(o + 4 * k).unwrap_or(0) } else { 0 }));
        }
        Some(c)
    }

    fn offset(&self, s: i32) -> usize {
        (s as i64 + 1).max(0) as usize * self.sector
    }

    fn read(&self, start: i32, size: Option<usize>) -> Vec<u8> {
        gather(self.d.0, &self.fat, start, self.sector, self.sector, size)
    }

    /// Adıyla akış. Küçük akışlar kök girdinin mini akışındadır.
    fn stream(&self, name: &str) -> Option<Vec<u8>> {
        let d = self.d;
        let dir = self.read(d.i32(48)?, None);
        let name: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let (mut root, mut found) = (None, None);
        for e in dir.chunks_exact(128) {
            let n = Le(e).i16(64)?;
            if !(2..=64).contains(&n) {
                continue;
            }
            let place = Some((Le(e).i32(116)?, Le(e).u32(120)?));
            match e[66] {
                5 => root = place,
                2 if e[..n as usize - 2] == name => found = place,
                _ => {}
            }
        }
        let (start, size) = found?;
        if size as i64 >= d.i32(56)? as i64 {
            return Some(self.read(start, Some(size)));
        }
        let (root_start, root_size) = root?;
        let mini = self.read(root_start, Some(root_size));
        let fat = self.read(d.i32(60)?, Some(d.u32(64)?.saturating_mul(self.sector)));
        let fat: Vec<i32> = fat.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let sector = 1 << d.u16(32).filter(|s| *s <= 16)?;
        Some(gather(&mini, &fat, start, sector, 0, Some(size)))
    }
}

/// Kesim zincirini birleştirir; `size` eldekinden büyükse eldeki kadar.
fn gather(d: &[u8], fat: &[i32], start: i32, sector: usize, base: usize, size: Option<usize>) -> Vec<u8> {
    let mut out = vec![];
    let mut s = start;
    // döngülü zincir: kesim sayısından uzun olamaz
    for _ in 0..fat.len() {
        let Some(&next) = usize::try_from(s).ok().and_then(|s| fat.get(s)) else { break };
        let Some(part) = d.get(base + s as usize * sector..) else { break };
        out.extend_from_slice(&part[..sector.min(part.len())]);
        s = next;
    }
    out.truncate(size.unwrap_or(usize::MAX));
    out
}

// ---------------------------------------------------------------- çıktı

/// Birim kare (u sağa, v aşağı) → çizim.
struct Frame<'a, S> {
    out: &'a mut S,
    layer: &'a str,
    o: [f64; 2],
    u: [f64; 2],
    v: [f64; 2],
    count: usize,
}

impl<S: Sink> Frame<'_, S> {
    fn head(&mut self, kind: &str, rgb: i32) {
        self.out.g(0, kind);
        self.out.g(8, self.layer);
        self.out.gi(420, rgb & 0xFF_FFFF);
        self.count += 1;
    }
    fn point(&mut self, k: i32, u: f64, v: f64) {
        let p = [0, 1].map(|i| self.o[i] + self.u[i] * u + self.v[i] * v);
        self.out.g(10 + k, &fixed6(p[0]));
        self.out.g(20 + k, &fixed6(p[1]));
    }
    fn line(&mut self, a: [f64; 2], b: [f64; 2], rgb: i32) {
        self.head("LINE", rgb);
        self.point(0, a[0], a[1]);
        self.point(1, b[0], b[1]);
    }
    /// Kutular: sol, üst, sağ, alt.
    fn fill(&mut self, [l, t, r, b]: [f64; 4], rgb: i32) {
        self.head("SOLID", rgb);
        for (k, (u, v)) in [(l, t), (r, t), (l, b), (r, b)].into_iter().enumerate() {
            self.point(k as i32, u, v);
        }
    }
    fn rect(&mut self, [l, t, r, b]: [f64; 4], rgb: i32) {
        self.line([l, t], [r, t], rgb);
        self.line([r, t], [r, b], rgb);
        self.line([r, b], [l, b], rgb);
        self.line([l, b], [l, t], rgb);
    }
    /// `at` taban çizgisinde; `h` birim karede yükseklik; `align` 0 sol, 1 orta, 2 sağ.
    fn text(&mut self, at: [f64; 2], h: f64, s: &str, rgb: i32, rot: f64, align: i32) {
        self.head("TEXT", rgb);
        self.point(0, at[0], at[1]);
        self.out.g(40, &fixed6(h * hypot(self.v[0], self.v[1])));
        self.out.g(1, s);
        let r = to_degrees(atan2(self.u[1], self.u[0])) + rot;
        if r.abs() > 1e-9 {
            self.out.g(50, &fixed6(r));
        }
        if align != 0 {
            self.out.gi(72, align);
            self.point(1, at[0], at[1]);
        }
    }
}

/// Java `"%.6f"`: en kısa ondalık gösterim yarım yukarı yuvarlanır (Rust ikili değeri yuvarlar).
fn fixed6(v: f64) -> String {
    let e = format!("{:e}", v.abs());
    let (m, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: Vec<u8> = m.bytes().filter(|b| *b != b'.').map(|b| b - b'0').collect();
    // milyonda bir biriminde tam sayı; digits[k] basamağı 10^(exp + 6 − k)
    let mut n: Vec<u8> =
        (0..=(exp + 6).max(0)).map(|k| if exp + 6 < 0 { 0 } else { digits.get(k as usize).copied().unwrap_or(0) }).collect();
    let cut = exp + 7;
    if cut >= 0 && digits.get(cut as usize).is_some_and(|d| *d >= 5) {
        let mut k = n.len();
        loop {
            if k == 0 {
                n.insert(0, 1);
                break;
            }
            k -= 1;
            if n[k] < 9 {
                n[k] += 1;
                break;
            }
            n[k] = 0;
        }
    }
    while n.len() < 7 {
        n.insert(0, 0);
    }
    let s: String = n.iter().map(|d| (d + b'0') as char).collect();
    let (int, frac) = s.split_at(s.len() - 6);
    let int = int.trim_start_matches('0');
    format!("{}{}.{frac}", if v.is_sign_negative() { "-" } else { "" }, if int.is_empty() { "0" } else { int })
}

// ---------------------------------------------------------------- WMF

#[derive(Clone)]
enum Tool {
    /// renk; boş kalem `None`
    Pen(Option<i32>),
    Brush(Option<i32>),
    Font(Rc<Font>),
    /// palet, bölge, desen fırçası: numara tutar
    Other,
}

struct Font {
    height: i32,
    /// 1/10 derece
    rot: i32,
    charset: Charset,
}

fn charset(n: u8) -> Charset {
    Charset::named(match n {
        238 => "windows-1250",
        204 => "windows-1251",
        161 => "windows-1253",
        2 => "windows-1252",
        _ => "windows-1254",
    })
}

#[derive(Clone)]
struct State {
    pen: Option<i32>,
    brush: Option<i32>,
    font: Rc<Font>,
    text: i32,
    back: i32,
    opaque: bool,
    align: i32,
}

struct Player<'a, 'f, S> {
    d: Le<'a>,
    w: &'a mut Frame<'f, S>,
    tools: Vec<Option<Tool>>,
    st: State,
    saved: Vec<State>,
    origin: [f64; 2],
    extent: [f64; 2],
    cur: [f64; 2],
}

const SET_WINDOW_ORG: usize = 0x020B;
const SET_WINDOW_EXT: usize = 0x020C;
const MAX_TOOLS: usize = 4096;

fn play<S: Sink>(data: &[u8], w: &mut Frame<S>) -> Option<()> {
    let d = Le(data);
    let xy = |at: usize| Some([d.i16(at + 2)? as f64, d.i16(at)? as f64]);
    let (mut p, mut origin, mut extent) = (0, [0.0; 2], [0.0; 2]);
    if d.u32(0)? == 0x9AC6_CDD7 {
        // yerleştirilebilir başlık: sınır kutusu
        let [l, t, r, b] = [d.i16(6)?, d.i16(8)?, d.i16(10)?, d.i16(12)?];
        (origin, extent) = ([l as f64, t as f64], [(r - l) as f64, (b - t) as f64]);
        p = 22;
    }
    p += usize::try_from(d.i16(p + 2)?).ok()? * 2;
    // (kayıt boyu, işlev, veri konumu)
    let record = |p: usize| Some((usize::try_from(d.i32(p)?).ok().filter(|n| *n >= 3)?.checked_mul(2)?, d.u16(p + 4)?, p + 6));
    // pencere ölçüsü bilinmeden çizilemez: önce kayıtlar taranır
    if extent.contains(&0.0) {
        let mut q = p;
        while let Some((size, f, at)) = record(q) {
            match f {
                SET_WINDOW_EXT => extent = xy(at)?,
                SET_WINDOW_ORG => origin = xy(at)?,
                0 => break,
                _ => {}
            }
            q = q.checked_add(size)?;
        }
    }
    if extent.contains(&0.0) {
        return None;
    }
    // AutoCAD çerçeveyi opak beyaz zeminle gösterir
    w.fill([0.0, 0.0, 1.0, 1.0], 0xFF_FFFF);
    let font = Rc::new(Font { height: -12, rot: 0, charset: charset(162) });
    let st = State { pen: Some(0), brush: Some(0xFF_FFFF), font, text: 0, back: 0xFF_FFFF, opaque: true, align: 0 };
    let mut m = Player { d, w, tools: vec![], st, saved: vec![], origin, extent, cur: [0.0; 2] };
    while let Some((size, f, at)) = record(p) {
        if f == 0 || p.checked_add(size)? > data.len() {
            break;
        }
        m.record(f, at, size - 6); // eksik kayıt atlanır
        p += size;
    }
    Some(())
}

impl<S: Sink> Player<'_, '_, S> {
    fn u(&self, x: f64) -> f64 {
        (x - self.origin[0]) / self.extent[0]
    }
    fn v(&self, y: f64) -> f64 {
        (y - self.origin[1]) / self.extent[1]
    }
    fn uv(&self, p: [f64; 2]) -> [f64; 2] {
        [self.u(p[0]), self.v(p[1])]
    }
    fn num(&self, at: usize) -> Option<f64> {
        self.d.i16(at).map(f64::from)
    }
    /// Meta dosyası noktaları y, x sırasıyla.
    fn yx(&self, at: usize) -> Option<[f64; 2]> {
        Some([self.num(at + 2)?, self.num(at)?])
    }
    /// 0x00BBGGRR → 0xRRGGBB
    fn rgb(&self, at: usize) -> Option<i32> {
        let c = self.d.i32(at)?;
        Some((c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF)
    }
    fn fill(&mut self, a: [f64; 2], b: [f64; 2], rgb: i32) {
        let ([l, t], [r, b]) = (self.uv(a), self.uv(b));
        self.w.fill([l, t, r, b], rgb);
    }
    fn add(&mut self, t: Tool) {
        if let Some(slot) = self.tools.iter_mut().find(|t| t.is_none()) {
            *slot = Some(t);
        } else if self.tools.len() < MAX_TOOLS {
            self.tools.push(Some(t));
        }
    }

    fn record(&mut self, f: usize, a: usize, len: usize) -> Option<()> {
        let d = self.d;
        match f {
            SET_WINDOW_ORG => self.origin = self.yx(a)?,
            SET_WINDOW_EXT => self.extent = self.yx(a)?,
            0x0209 => self.st.text = self.rgb(a)?,
            0x0201 => self.st.back = self.rgb(a)?,
            0x0102 => self.st.opaque = d.i16(a)? == 2,
            0x012E => self.st.align = d.i16(a)?,
            // SAVEDC, RESTOREDC
            0x001E => self.saved.push(self.st.clone()),
            0x0127 => self.st = self.saved.pop()?,
            // CREATEPENINDIRECT, CREATEBRUSHINDIRECT, CREATEFONTINDIRECT
            0x02FA => {
                let c = self.rgb(a + 6)?;
                self.add(Tool::Pen((d.i16(a)? & 0xF != 5).then_some(c)));
            }
            0x02FC => {
                let c = self.rgb(a + 2)?;
                self.add(Tool::Brush((d.i16(a)? != 1).then_some(c)));
            }
            0x02FB => {
                let font = Font { height: d.i16(a)?, rot: d.i16(a + 4)?, charset: charset(*d.0.get(a + 13)?) };
                self.add(Tool::Font(Rc::new(font)));
            }
            0x00F7 | 0x06FF | 0x0142 | 0x01F9 => self.add(Tool::Other),
            // SELECTOBJECT, DELETEOBJECT
            0x012D => match self.tools.get(d.u16(a)?)?.clone()? {
                Tool::Pen(p) => self.st.pen = p,
                Tool::Brush(b) => self.st.brush = b,
                Tool::Font(f) => self.st.font = f,
                Tool::Other => {}
            },
            0x01F0 => *self.tools.get_mut(d.u16(a)?)? = None,
            // MOVETO, LINETO
            0x0214 => self.cur = self.yx(a)?,
            0x0213 => {
                let p = self.yx(a)?;
                if let Some(c) = self.st.pen {
                    self.w.line(self.uv(self.cur), self.uv(p), c);
                }
                self.cur = p;
            }
            0x0325 | 0x0324 => self.polygon(a, f == 0x0324)?,
            // RECTANGLE: alt, sağ, üst, sol
            0x041B => {
                let [b, r, t, l] = [self.num(a)?, self.num(a + 2)?, self.num(a + 4)?, self.num(a + 6)?];
                if let Some(c) = self.st.brush {
                    self.fill([l, t], [r, b], c);
                }
                if let Some(c) = self.st.pen {
                    let ([l, t], [r, b]) = (self.uv([l, t]), self.uv([r, b]));
                    self.w.rect([l, t, r, b], c);
                }
            }
            // DIBBITBLT (bitmapsiz) / PATBLT: fırçayla dolgu
            0x0940 | 0x061D => {
                let op = d.i32(a)?;
                let brush = self.st.brush?;
                if f == 0x0940 && len > 22 {
                    return None;
                }
                let at = if f == 0x061D { a + 4 } else { a + 10 }; // ayrılmış + kaynak y, x
                let ([w, h], [x, y]) = (self.yx(at)?, self.yx(at + 4)?);
                let color = match op {
                    0x42 => 0,
                    0xFF_0062 => 0xFF_FFFF,
                    _ => brush,
                };
                self.fill([x, y], [x + w, y + h], color);
            }
            // EXTTEXTOUT
            0x0A32 => {
                let at = self.yx(a)?;
                let (n, opt) = (d.i16(a + 4)?, d.i16(a + 6)?);
                let mut s = a + 8;
                if opt & 6 != 0 {
                    if opt & 2 != 0 && self.st.opaque {
                        let [l, t, r, b] = [self.num(s)?, self.num(s + 2)?, self.num(s + 4)?, self.num(s + 6)?];
                        if r > l && b > t {
                            self.fill([l, t], [r, b], self.st.back);
                        }
                    }
                    s += 8;
                }
                if n > 0 && s + n as usize <= a + len {
                    self.text(at, d.0.get(s..s + n as usize)?);
                }
            }
            // TEXTOUT
            0x0521 => {
                let n = usize::try_from(d.i16(a)?).ok().filter(|n| *n > 0)?;
                let q = a + 2 + ((n + 1) & !1);
                if q + 4 <= a + len + 2 {
                    self.text(self.yx(q)?, d.0.get(a + 2..a + 2 + n)?);
                }
            }
            _ => {}
        }
        Some(())
    }

    fn polygon(&mut self, a: usize, closed: bool) -> Option<()> {
        let n = usize::try_from(self.d.i16(a)?).ok()?;
        let p: Vec<[f64; 2]> = (0..n).map(|k| Some([self.num(a + 2 + 4 * k)?, self.num(a + 4 + 4 * k)?])).collect::<Option<_>>()?;
        if let (true, 4, Some(c)) = (closed, n, self.st.brush) {
            let range = |i: usize| p.iter().fold((f64::MAX, f64::MIN), |(a, b), q| (a.min(q[i]), b.max(q[i])));
            let ((l, r), (t, b)) = (range(0), range(1));
            // eksenlere koşut dikdörtgen: iki ayrı x ve iki ayrı y
            if l < r && t < b && p.iter().all(|q| (q[0] == l || q[0] == r) && (q[1] == t || q[1] == b)) {
                self.fill([l, t], [r, b], c);
            }
        }
        let c = self.st.pen?;
        for q in p.windows(2) {
            self.w.line(self.uv(q[0]), self.uv(q[1]), c);
        }
        if closed && n > 2 {
            self.w.line(self.uv(p[n - 1]), self.uv(p[0]), c);
        }
        Some(())
    }

    /// Hizalamaya göre taban çizgisi; yükseklik büyük harf yüksekliğidir (≈ 0,72 em).
    fn text(&mut self, at: [f64; 2], raw: &[u8]) {
        let s = self.st.font.charset.decode(raw).replace('\0', "");
        let s = s.trim_end_matches(pegax_model::text::is_space);
        let h = self.st.font.height;
        let em = if h < 0 { -h as f64 } else { h as f64 * 0.87 };
        if s.is_empty() || em <= 0.0 {
            return;
        }
        let al = self.st.align;
        let base = match al & 24 {
            24 => at[1],
            8 => at[1] - em * 0.21,
            _ => at[1] + em * 0.905,
        };
        let align = match al & 6 {
            6 => 1,
            2 => 2,
            _ => 0,
        };
        let height = em * 0.716 / self.extent[1].abs();
        self.w.text(self.uv([at[0], base]), height, s, self.st.text, self.st.font.rot as f64 / 10.0, align);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_notation_rounds_shortest_decimal_half_up() {
        let cases = [
            (0.0, "0.000000"),
            (-0.0, "-0.000000"),
            (1.0000005, "1.000001"), // ikili değeri 1.00000049999…
            (0.0000005, "0.000001"),
            (0.00000049, "0.000000"),
            (999.9999996, "1000.000000"),
            (434077.4745804798, "434077.474580"),
            (-12.5, "-12.500000"),
            (1e22, "10000000000000000000000.000000"),
        ];
        for (v, s) in cases {
            assert_eq!(fixed6(v), s);
        }
    }

    #[test]
    fn truncated_containers_do_not_panic() {
        let mut d = b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1".to_vec();
        d.resize(600, 0xFF);
        assert!(picture(&d).is_none());
        d[30..34].copy_from_slice(&[9, 0, 6, 0]);
        assert!(picture(&d).is_none());
        assert!(presentation(&[0; 60]).is_none());
    }
}
