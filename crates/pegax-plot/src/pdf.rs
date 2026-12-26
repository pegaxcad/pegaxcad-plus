//! Vektör PDF 1.7 yazıcısı. Ölçüler sayfada milimetre, sol alt köşeden.

use crate::font::Font;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

const MM: f64 = 72.0 / 25.4;
pub type P = [f64; 2];

#[derive(Default)]
pub struct Pdf {
    pub font: Font,
    /// kullanılan harfler
    used: BTreeMap<u16, char>,
    pages: Vec<([f64; 2], Vec<u8>)>,
    images: Vec<(Vec<u8>, [u32; 2])>,
    /// kullanılan opaklıklar, yüzde
    alphas: BTreeSet<u8>,
    /// açılıp kapanan katmanlar
    layers: Vec<String>,
    /// yer imleri: ad, sayfa, düzey (0 pafta, 1 onun görünümü)
    marks: Vec<(String, usize, u8)>,
    /// sayfaların coğrafi pencereleri
    geo: Vec<(usize, Geo)>,
}

/// Sayfadaki pencerenin yeryüzündeki yeri (ISO 32000-2, 12.10): okuyucu imlecin koordinatını bundan verir.
#[derive(Clone, Debug, PartialEq)]
pub struct Geo {
    /// pencere, mm
    pub window: [f64; 4],
    /// sol alt, sol üst, sağ üst, sağ alt köşelerin enlem ve boylamı, sistemin kendi datumunda
    pub corners: [[f64; 2]; 4],
    pub epsg: i32,
    pub wkt: String,
}

/// Üç kanallı JPEG'in eni ve boyu, piksel; başka dosyada `None`.
pub fn jpeg_size(b: &[u8]) -> Option<[u32; 2]> {
    let mut at = if b.starts_with(&[0xff, 0xd8]) { 2 } else { return None };
    loop {
        let h = b.get(at..at + 4).filter(|h| h[0] == 0xff)?;
        // SOF0–SOF2: boy ve en
        if (0xc0..=0xc2).contains(&h[1]) {
            let f = b.get(at + 5..at + 10)?;
            let n = |i: usize| u32::from(f[i]) << 8 | u32::from(f[i + 1]);
            return (f[4] == 3 && n(0) > 0 && n(2) > 0).then(|| [n(2), n(0)]);
        }
        at += 2 + (usize::from(h[2]) << 8 | usize::from(h[3]));
    }
}

/// Yazı; `h` büyük harf yüksekliği, mm. `ax`: 0 sol, 0,5 orta, 1 sağ; `ay`: 0 taban, 0,5 orta, 1 üst. Açı derece.
#[derive(Clone, Copy, Debug)]
pub struct Label {
    pub h: f64,
    pub rot: f64,
    pub ax: f64,
    pub ay: f64,
}
impl Label {
    pub const fn new(h: f64) -> Label {
        Label { h, rot: 0.0, ax: 0.0, ay: 0.0 }
    }
    pub const fn at(self, ax: f64, ay: f64) -> Label {
        Label { ax, ay, ..self }
    }
    pub const fn turn(self, rot: f64) -> Label {
        Label { rot, ..self }
    }
}

/// Çizilen sayfa.
pub struct Page<'a> {
    pub size: [f64; 2],
    font: &'a Font,
    used: &'a mut BTreeMap<u16, char>,
    out: Vec<u8>,
    width: f64,
    stroke: u32,
    fill: u32,
    /// dolgunun opaklığı, yüzde
    alpha: u8,
    alphas: &'a mut BTreeSet<u8>,
    layers: &'a mut Vec<String>,
}

/// Sayı: en çok `N` ondalık, gereksiz sıfırsız.
fn num(out: &mut Vec<u8>, v: f64, digits: usize) {
    let at = out.len();
    let _ = write!(out, "{v:.digits$}");
    if digits > 0 {
        while out.last() == Some(&b'0') {
            out.pop();
        }
        if out.last() == Some(&b'.') {
            out.pop();
        }
    }
    if &out[at..] == b"-0" {
        out.remove(at);
    }
    out.push(b' ');
}

impl<'a> Page<'a> {
    pub fn font(&self) -> &'a Font {
        self.font
    }
    fn nums(&mut self, v: &[f64], digits: usize) {
        v.iter().for_each(|v| num(&mut self.out, *v, digits));
    }
    fn op(&mut self, s: &str) {
        self.out.extend(s.as_bytes());
        self.out.push(b'\n');
    }
    fn color(&mut self, rgb: u32, op: &str) {
        self.nums(&[16, 8, 0].map(|s| (rgb >> s & 0xff) as f64 / 255.0), 3);
        self.op(op);
    }
    /// Sonraki çizgilerin rengi (0xRRGGBB) ve kalınlığı, mm.
    pub fn pen(&mut self, rgb: u32, width: f64) {
        if self.stroke != rgb {
            self.stroke = rgb;
            self.color(rgb, "RG");
        }
        if self.width != width {
            self.width = width;
            self.nums(&[width], 3);
            self.op("w");
        }
    }
    pub fn ink(&mut self, rgb: u32) {
        if self.fill != rgb {
            self.fill = rgb;
            self.color(rgb, "rg");
        }
    }
    /// Sonraki dolguların opaklığı, yüzde (1–100).
    pub fn fade(&mut self, percent: u8) {
        if self.alpha != percent {
            self.alpha = percent;
            self.alphas.insert(percent);
            self.op(&format!("/A{percent} gs"));
        }
    }
    pub fn dash(&mut self, pattern: &[f64]) {
        self.out.push(b'[');
        self.nums(pattern, 2);
        self.op("] 0 d");
    }
    fn trace(&mut self, p: &[P]) {
        for (i, q) in p.iter().enumerate() {
            self.nums(q, 3);
            self.op(if i == 0 { "m" } else { "l" });
        }
    }
    pub fn line(&mut self, p: &[P]) {
        if p.len() > 1 {
            self.trace(p);
            self.op("S");
        }
    }
    pub fn area(&mut self, p: &[P]) {
        self.trace(p);
        self.op("h f");
    }
    /// Kapalı şekil; `[x0, y0, x1, y1]`.
    pub fn rect(&mut self, [x0, y0, x1, y1]: [f64; 4], fill: bool) {
        self.nums(&[x0, y0, x1 - x0, y1 - y0], 3);
        self.op(if fill { "re f" } else { "re S" });
    }
    /// Üçgenler tek yolda: ortak kenarlarda dikiş görünmez.
    pub fn triangles(&mut self, t: impl Iterator<Item = [P; 3]>) {
        let mut n = 0;
        for [a, mut b, mut c] in t {
            let turn = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if turn < 0.0 {
                std::mem::swap(&mut b, &mut c);
            }
            self.trace(&[a, b, c]);
            self.op("h");
            n += 1;
            if n % 2000 == 0 {
                self.op("f");
            }
        }
        if n % 2000 != 0 {
            self.op("f");
        }
    }
    /// `f`'nin çizdikleri dikdörtgenin dışına taşmaz.
    pub fn clipped(&mut self, [x0, y0, x1, y1]: [f64; 4], f: impl FnOnce(&mut Self)) {
        self.inside(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], f);
    }
    /// `f`'nin çizdikleri çokgenin dışına taşmaz.
    pub fn inside(&mut self, frame: &[P], f: impl FnOnce(&mut Self)) {
        let state = (self.width, self.stroke, self.fill, self.alpha);
        self.op("q");
        self.trace(frame);
        self.op("h W n");
        f(self);
        self.op("Q");
        (self.width, self.stroke, self.fill, self.alpha) = state;
    }
    /// `f`'nin çizdiklerinden çokgenin içi görünmez.
    pub fn outside(&mut self, hole: &[P], f: impl FnOnce(&mut Self)) {
        const FAR: f64 = 1e4;
        let state = (self.width, self.stroke, self.fill, self.alpha);
        self.op("q");
        self.trace(&[[-FAR, -FAR], [FAR, -FAR], [FAR, FAR], [-FAR, FAR]]);
        self.op("h");
        self.trace(hole);
        self.op("h W* n");
        f(self);
        self.op("Q");
        (self.width, self.stroke, self.fill, self.alpha) = state;
    }
    /// `f`'nin çizdikleri okuyucuda bu adla açılıp kapanır.
    pub fn on_layer(&mut self, name: &str, f: impl FnOnce(&mut Self)) {
        self.begin_layer(name);
        f(self);
        self.end_layer();
    }
    pub fn begin_layer(&mut self, name: &str) {
        let i = self.layers.iter().position(|l| l == name).unwrap_or_else(|| {
            self.layers.push(name.to_owned());
            self.layers.len() - 1
        });
        self.op(&format!("/OC /L{i} BDC"));
    }
    pub fn end_layer(&mut self) {
        self.op("EMC");
    }
    /// Resim, dikdörtgeni bütünüyle kaplar.
    pub fn image(&mut self, i: usize, [x0, y0, x1, y1]: [f64; 4]) {
        self.op("q");
        self.nums(&[x1 - x0, 0.0, 0.0, y1 - y0, x0, y0], 3);
        self.op(&format!("cm /I{i} Do Q"));
    }
    /// Resim, sol üst köşesi `o`, sağ üstü `x`, sol altı `y` olacak biçimde çarpılır.
    pub fn picture(&mut self, i: usize, o: P, x: P, y: P) {
        self.op("q");
        self.nums(&[x[0] - o[0], x[1] - o[1], o[0] - y[0], o[1] - y[1], y[0], y[1]], 4);
        self.op(&format!("cm /I{i} Do Q"));
    }
    /// Büyük harf yüksekliği `h` olan yazının genişliği, mm.
    pub fn text_width(&self, s: &str, h: f64) -> f64 {
        self.font.width(s) * h / self.font.cap
    }
    pub fn text(&mut self, p: P, s: &str, l: Label) {
        let w = self.text_width(s, l.h);
        let (sin, cos) = turn(l.rot);
        let (dx, dy) = (-l.ax * w, -l.ay * l.h);
        self.glyphs([p[0] + dx * cos - dy * sin, p[1] + dx * sin + dy * cos], [cos, sin, -sin, cos], l.h / self.font.cap, s);
    }
    /// Sığmazsa küçültülen yazı.
    pub fn fit(&mut self, p: P, s: &str, l: Label, width: f64) {
        let w = self.text_width(s, l.h);
        self.text(p, s, Label { h: if w > width { l.h * width / w } else { l.h }, ..l });
    }
    /// Kalemle çevresi de çizilen (kalın) yazı.
    pub fn bold(&mut self, p: P, m: [f64; 4], em: f64, s: &str) {
        self.op("2 Tr");
        self.glyphs(p, m, em, s);
        self.op("0 Tr");
    }
    /// Tabanının başı `p`'de, harf eksenleri `m` ile çevrilmiş yazı; `em` mm.
    pub fn glyphs(&mut self, p: P, m: [f64; 4], em: f64, s: &str) {
        if s.trim().is_empty() {
            return;
        }
        self.op("BT");
        self.nums(&m.map(|v| v * em), 5);
        self.nums(&p, 3);
        self.op("Tm");
        self.out.push(b'<');
        for c in s.chars().filter(|c| !c.is_control()) {
            let g = self.font.glyph(c);
            self.used.entry(g).or_insert(c);
            let _ = write!(self.out, "{g:04X}");
        }
        self.op("> Tj ET");
    }
}

/// Derecenin sinüsü ve kosinüsü; dik açılarda tam.
pub fn turn(deg: f64) -> (f64, f64) {
    match deg.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        d => (pegax_geom::math::sin(d.to_radians()), pegax_geom::math::cos(d.to_radians())),
    }
}

impl Pdf {
    /// `size` mm.
    pub fn page(&mut self, size: [f64; 2], draw: impl FnOnce(&mut Page)) {
        let mut p = Page {
            size,
            font: &self.font,
            used: &mut self.used,
            out: vec![],
            width: -1.0,
            stroke: 0,
            fill: 0,
            alpha: 100,
            alphas: &mut self.alphas,
            layers: &mut self.layers,
        };
        p.nums(&[MM, 0.0, 0.0, MM, 0.0, 0.0], 6);
        p.op("cm 1 J 1 j /F 1 Tf");
        draw(&mut p);
        self.pages.push((size, p.out));
    }
    /// Sayfalarda [`Page::image`] ile çizilecek JPEG; sırasını verir.
    pub fn image(&mut self, jpeg: Vec<u8>) -> Option<usize> {
        let size = jpeg_size(&jpeg)?;
        self.images.push((jpeg, size));
        Some(self.images.len() - 1)
    }
    /// Son sayfaya giden yer imi.
    pub fn mark(&mut self, name: &str, level: u8) {
        self.marks.push((name.to_owned(), self.pages.len().saturating_sub(1), level));
    }
    /// Son sayfanın coğrafi penceresi.
    pub fn locate(&mut self, g: Geo) {
        self.geo.push((self.pages.len().saturating_sub(1), g));
    }
    pub fn pages(&self) -> usize {
        self.pages.len()
    }
    pub fn finish(self, title: &str) -> Vec<u8> {
        // 1 katalog, 2 sayfalar, 3 bilgi, 4 yazı tipi, 5 harf tipi, 6 tanımı, 7 dosyası, 8 metin eşlemesi, 9… sayfa ve içeriği, sonra
        // resimler, katmanlar, yer imleri
        let (font, used) = (&self.font, &self.used);
        let mut w = Writer { out: b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec(), at: vec![] };
        let layers = 9 + 2 * self.pages.len() + self.images.len();
        let marks = layers + self.layers.len();
        let mut root = String::new();
        if !self.layers.is_empty() {
            let all: String = (0..self.layers.len()).map(|i| format!("{} 0 R ", layers + i)).collect();
            root += &format!(" /OCProperties << /OCGs [{all}] /D << /Order [{all}] /ON [{all}] >> >>");
        }
        if !self.marks.is_empty() {
            root += &format!(" /Outlines {marks} 0 R /PageMode /UseOutlines");
        }
        w.object(&format!("<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << /PrintScaling /None /DisplayDocTitle true >>{root} >>"));
        let kids: Vec<_> = (0..self.pages.len()).map(|i| format!("{} 0 R", 9 + 2 * i)).collect();
        w.object(&format!("<< /Type /Pages /Count {} /Kids [{}] >>", kids.len(), kids.join(" ")));
        let utf16 = |s: &str| s.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>();
        w.object(&format!("<< /Title <FEFF{}> /Producer (PegaXCad+) >>", utf16(title)));
        w.object("<< /Type /Font /Subtype /Type0 /BaseFont /PEGAXC+LiberationSans /Encoding /Identity-H /DescendantFonts [5 0 R] /ToUnicode 8 0 R >>");
        let widths: String = used.keys().map(|g| format!("{g} [{:.0}] ", font.advance(*g) * 1000.0)).collect();
        w.object(&format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /PEGAXC+LiberationSans /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> \
             /FontDescriptor 6 0 R /CIDToGIDMap /Identity /DW 1000 /W [{widths}] >>"
        ));
        let k = |v: f64| (v * 1000.0).round();
        w.object(&format!(
            "<< /Type /FontDescriptor /FontName /PEGAXC+LiberationSans /Flags 4 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} \
             /CapHeight {} /StemV 80 /FontFile2 7 0 R >>",
            k(font.bbox[0]),
            k(font.bbox[1]),
            k(font.bbox[2]),
            k(font.bbox[3]),
            k(font.ascent),
            k(font.descent),
            k(font.cap)
        ));
        let file = font.subset(used.keys().copied());
        w.stream(&format!("/Length1 {}", file.len()), &file);
        let mut map = String::from(
            "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /PEGAXC def /CMapType 2 def\n\
             1 begincodespacerange <0000> <FFFF> endcodespacerange\n",
        );
        for part in used.iter().collect::<Vec<_>>().chunks(100) {
            map += &format!("{} beginbfchar\n", part.len());
            for (g, c) in part {
                map += &format!("<{g:04X}> <{}>\n", utf16(&c.to_string()));
            }
            map += "endbfchar\n";
        }
        map += "endcmap CMapName currentdict /CMap defineresource pop end end\n";
        w.stream("", map.as_bytes());
        let first = 9 + 2 * self.pages.len();
        let images: String = (0..self.images.len()).map(|i| format!("/I{i} {} 0 R ", first + i)).collect();
        let images = if images.is_empty() { images } else { format!(" /XObject << {images}>>") };
        let alphas: String = self.alphas.iter().map(|a| format!("/A{a} << /ca {} >> ", *a as f64 / 100.0)).collect();
        let alphas = if alphas.is_empty() { alphas } else { format!(" /ExtGState << {alphas}>>") };
        let own: String = (0..self.layers.len()).map(|i| format!("/L{i} {} 0 R ", layers + i)).collect();
        let own = if own.is_empty() { own } else { format!(" /Properties << {own}>>") };
        let geo = |page: usize| {
            let one = |g: &Geo| {
                let b = g.window.map(|v| (v * MM * 1e4).round() / 1e4);
                let at: String = g.corners.iter().map(|c| format!("{:.11} {:.11} ", c[0], c[1])).collect();
                let wkt = g.wkt.replace('\\', "").replace('(', "\\(").replace(')', "\\)");
                format!(
                    "<< /Type /Viewport /BBox [{} {} {} {}] /Measure << /Type /Measure /Subtype /GEO /Bounds [0 0 0 1 1 1 1 0] \
                     /LPTS [0 0 0 1 1 1 1 0] /GPTS [{at}] /PDU [/M /SQM /DEG] /GCS << /Type /PROJCS /EPSG {} /WKT ({wkt}) >> >> >> ",
                    b[0], b[1], b[2], b[3], g.epsg
                )
            };
            let all: String = self.geo.iter().filter(|g| g.0 == page).map(|g| one(&g.1)).collect();
            if all.is_empty() {
                all
            } else {
                format!(" /VP [{all}]")
            }
        };
        for (i, (size, content)) in self.pages.iter().enumerate() {
            let [pw, ph] = size.map(|v| (v * MM * 1000.0).round() / 1000.0);
            w.object(&format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw} {ph}] /Resources << /Font << /F 4 0 R >>{images}{alphas}{own} >>{} /Contents {} 0 R >>",
                geo(i),
                10 + 2 * i
            ));
            w.stream("", content);
        }
        for (jpeg, [x, y]) in &self.images {
            w.begin();
            let _ = writeln!(
                w.out,
                "<< /Type /XObject /Subtype /Image /Width {x} /Height {y} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream",
                jpeg.len()
            );
            w.out.extend(jpeg);
            w.out.extend(b"\nendstream\nendobj\n");
        }
        for l in &self.layers {
            w.object(&format!("<< /Type /OCG /Name <FEFF{}> >>", utf16(l)));
        }
        self.outline(&mut w, marks);
        w.finish()
    }
}

impl Pdf {
    /// Yer imleri: düzeyi 1 olan, kendinden önceki 0 düzeylinin altındadır.
    fn outline(&self, w: &mut Writer, root: usize) {
        let m = &self.marks;
        if m.is_empty() {
            return;
        }
        let id = |i: usize| root + 1 + i;
        let top: Vec<usize> = (0..m.len()).filter(|i| m[*i].2 == 0).collect();
        let below = |i: usize| (i + 1..m.len()).take_while(|k| m[*k].2 > 0).collect::<Vec<_>>();
        let ends = |l: &[usize]| match l {
            [] => String::new(),
            _ => format!(" /First {} 0 R /Last {} 0 R /Count {}", id(l[0]), id(l[l.len() - 1]), l.len()),
        };
        w.object(&format!("<< /Type /Outlines{} >>", ends(&top)));
        for (i, (name, page, level)) in m.iter().enumerate() {
            let parent = if *level == 0 { None } else { top.iter().rev().find(|t| **t < i).copied() };
            let row = parent.map_or_else(|| top.clone(), below);
            let at = row.iter().position(|k| *k == i).unwrap_or(0);
            let near = |k: Option<&usize>, key: &str| k.map_or(String::new(), |k| format!(" /{key} {} 0 R", id(*k)));
            let title: String = name.encode_utf16().map(|u| format!("{u:04X}")).collect();
            let kids = if *level == 0 { ends(&below(i)).replace("/Count ", "/Count -") } else { String::new() };
            w.object(&format!(
                "<< /Title <FEFF{title}> /Parent {} 0 R /Dest [{} 0 R /Fit]{}{}{kids} >>",
                parent.map_or(root, id),
                9 + 2 * page,
                near(at.checked_sub(1).and_then(|k| row.get(k)), "Prev"),
                near(row.get(at + 1), "Next"),
            ));
        }
    }
}

struct Writer {
    out: Vec<u8>,
    at: Vec<usize>,
}
impl Writer {
    fn begin(&mut self) {
        self.at.push(self.out.len());
        let _ = writeln!(self.out, "{} 0 obj", self.at.len());
    }
    fn object(&mut self, body: &str) {
        self.begin();
        let _ = writeln!(self.out, "{body}\nendobj");
    }
    fn stream(&mut self, keys: &str, data: &[u8]) {
        let z = miniz_oxide::deflate::compress_to_vec_zlib(data, 6);
        self.begin();
        let _ = writeln!(self.out, "<< {keys} /Filter /FlateDecode /Length {} >>\nstream", z.len());
        self.out.extend(z);
        self.out.extend(b"\nendstream\nendobj\n");
    }
    fn finish(mut self) -> Vec<u8> {
        let start = self.out.len();
        let n = self.at.len() + 1;
        let _ = write!(self.out, "xref\n0 {n}\n0000000000 65535 f \n");
        for a in &self.at {
            let _ = writeln!(self.out, "{a:010} 00000 n ");
        }
        let _ = write!(self.out, "trailer\n<< /Size {n} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{start}\n%%EOF\n");
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_short() {
        for (v, s) in [(1.0, "1 "), (0.5, "0.5 "), (-0.0001, "0 "), (100.0, "100 "), (12.3456, "12.346 "), (-3.25, "-3.25 ")] {
            let mut o = vec![];
            num(&mut o, v, 3);
            assert_eq!(std::str::from_utf8(&o).unwrap(), s);
        }
    }
}
