//! DXF R2000 (AC1015, ANSI_1254) yazma: AutoCAD 2000 ve sonrası ile DXF okuyan bütün programlar açar.
//! Şartname: `kaynak/kotlin/CadModel.kt` (`writeDxf`); hakemin bildiği kadarına indirilmiş belgede ([`Document::reduce`])
//! çıktı onunla bayt bayt aynıdır (`pegax-diff/src/save.rs`). Asıl belgede sayılar kısaltılmadan yazılır ve hakemin
//! bilmediği özellikler (elips, eğri, saydamlık, kullanıcı alanları, nokta adı) korunur.

use crate::num::fixed6;
use pegax_geom::math::{atan2, cos, sin, to_degrees, to_radians};
use pegax_geom::Affine;
use pegax_model::color::aci;
use pegax_model::document::BY_BLOCK;
use pegax_model::export::{block_name, det, java_order, sym_name, Color, Ent, Model, Shape, Space, Text};
use pegax_model::hatch::Hatch;
use pegax_model::text::{eq_ignore_case, sym_key, trim};
use pegax_model::{Document, Kind, NameId, TextStyle};
use std::collections::{HashMap, HashSet};
use std::io::Write;

/// AutoCAD'in istediği tablolar, düzenler ve sözlükler; çizimin kendisi yer tutuculara girer.
const TEMPLATE: &str = include_str!("r2000.txt");
/// İskeletteki sabit tanıtıcılar.
const LAYER_TABLE: &str = "1";
const PLOT_STYLE: &str = "13";
const BLOCK_TABLE: &str = "9";
const MODEL_SPACE: &str = "17";
const STANDARD: &str = "29";
/// Çizime özgü nesneler buradan başlar.
const FIRST_FREE: u64 = 0x1000;
/// Bu programın genişletilmiş verisi.
const APP: &str = "PEGAXCAD";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub written: usize,
    /// yazılmayan nesne: kâğıt alanı ve karşılığı olmayan türler
    pub dropped: usize,
}

/// Belgeyi DXF R2000 olarak yazar.
pub fn write(doc: &Document, out: &mut impl Write) -> std::io::Result<Summary> {
    let m = Model::new(doc);
    let mut w =
        Writer { m: &m, exact: !doc.reduced, next: FIRST_FREE, objects: Part(vec![], !doc.reduced), colors: HashMap::new(), written: 0 };
    // tanıtıcılar bu sırayla verilir; dosyadaki sıra başkadır
    let (layer_count, layers) = w.layers();
    let blocks = w.blocks();
    let handles: Vec<String> = blocks.iter().map(|_| w.handle()).collect();
    let mut records = w.part();
    for ((name, _), h) in blocks.iter().zip(&handles) {
        records.record("BLOCK_RECORD", h, BLOCK_TABLE, "AcDbBlockTableRecord");
        records.s(2, name);
        records.s(340, "0");
    }
    let mut contents = w.part();
    for ((name, space), h) in blocks.iter().zip(&handles) {
        w.block(&mut contents, name, *space, h);
    }
    let mut entities = w.part();
    w.space(&mut entities, &m.space(), MODEL_SPACE);
    let (style_count, styles) = w.styles();
    let (linetype_count, linetypes) = w.linetypes();
    let apps = w.apps();

    let b = m.bounds();
    let ok = b[0] <= b[2] && b.iter().all(|v| v.is_finite());
    let height = ((b[3] - b[1]).max((b[2] - b[0]) / 1.34) * 1.08).max(1.0);
    let view = if ok { [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, height] } else { [0.0, 0.0, 1000.0] };
    let ext = if ok { b } else { [0.0; 4] };
    let scale = if doc.linetype_scale > 1e-9 { doc.linetype_scale } else { 1.0 };
    let num = |v: f64| {
        let mut p = w.part();
        p.number(v);
        p.0
    };
    let mut rest = TEMPLATE;
    while let Some(k) = rest.find("{{") {
        out.write_all(&rest.as_bytes()[..k])?;
        let end = rest[k..].find("}}").map_or(rest.len(), |e| k + e + 2);
        let name = &rest[k + 2..end - 2];
        rest = &rest[end..];
        let part: Vec<u8> = match name {
            "VCX" => num(view[0]),
            "VCY" => num(view[1]),
            "VH" => num(view[2]),
            "X0" => num(ext[0]),
            "Y0" => num(ext[1]),
            "X1" => num(ext[2]),
            "Y1" => num(ext[3]),
            "LTSCALE" => num(scale),
            "LAYERCOUNT" => layer_count.to_string().into(),
            "BRCOUNT" => (blocks.len() + 2).to_string().into(),
            "STYLECOUNT" => style_count.to_string().into(),
            "LTCOUNT" => (linetype_count + 3).to_string().into(),
            "HANDSEED" => format!("{:X}", w.next + 1).into(),
            // bölümler kendi satır sonlarıyla gelir
            _ => {
                rest = rest.strip_prefix('\n').unwrap_or(rest);
                let p = match name {
                    "LAYERS" => &layers,
                    "BLOCKRECORDS" => &records,
                    "STYLES" => &styles,
                    "LTYPES" => &linetypes,
                    "APPS" => &apps,
                    "BLOCKS" => &contents,
                    "ENTITIES" => &entities,
                    "OBJECTS" => &w.objects,
                    _ => unreachable!("iskelette bilinmeyen yer tutucu"),
                };
                out.write_all(&p.0)?;
                continue;
            }
        };
        out.write_all(&part)?;
    }
    out.write_all(rest.as_bytes())?;
    Ok(Summary { written: w.written, dropped: m.dropped() })
}

/// Dosyanın bir bölümü: windows-1254 baytları.
#[derive(Default)]
struct Part(Vec<u8>, bool);

impl Part {
    fn code(&mut self, code: i32) {
        let _ = writeln!(self.0, "{code}");
    }
    /// Kod sayfasında olmayan karakter `\U+XXXX`, denetim karakteri boşluk olur.
    fn s(&mut self, code: i32, v: &str) {
        self.code(code);
        encode(v, &mut self.0);
        self.0.push(b'\n');
    }
    fn i(&mut self, code: i32, v: i32) {
        self.code(code);
        let _ = writeln!(self.0, "{v}");
    }
    fn d(&mut self, code: i32, v: f64) {
        self.code(code);
        self.number(v);
        self.0.push(b'\n');
    }
    /// Kısaltılmamış en kısa yazılış; hakemle karşılaştırmada altı ondalık.
    fn number(&mut self, v: f64) {
        let v = if v.is_finite() { v } else { 0.0 };
        let mut t = if self.1 { v.to_string() } else { fixed6(v).trim_end_matches('0').to_owned() };
        if t.ends_with('.') {
            t.push('0');
        } else if !t.contains('.') {
            t += ".0";
        }
        self.0.extend(t.bytes());
    }
    fn xyz(&mut self, code: i32, p: &[f64]) {
        for (k, v) in p.iter().enumerate() {
            self.d(code + 10 * k as i32, *v);
        }
    }
    /// Tablo kaydının başlığı.
    fn record(&mut self, kind: &str, handle: &str, owner: &str, class: &str) {
        self.s(0, kind);
        self.s(5, handle);
        self.s(330, owner);
        self.s(100, "AcDbSymbolTableRecord");
        self.s(100, class);
    }
}

fn encode(s: &str, out: &mut Vec<u8>) {
    if s.bytes().all(|b| matches!(b, 32..=127)) {
        return out.extend(s.bytes());
    }
    let mut buf = [0; 4];
    for c in s.chars() {
        match c {
            '\0'..='\x1f' => out.push(b' '),
            ' '..='\x7f' => out.push(c as u8),
            _ => {
                let (b, _, bad) = encoding_rs::WINDOWS_1254.encode(c.encode_utf8(&mut buf));
                // C1 denetim karakterlerinin Java'da karşılığı yoktur
                if bad || matches!(c, '\u{80}'..='\u{9f}') {
                    for u in c.encode_utf16(&mut [0; 2]) {
                        let _ = write!(out, "\\U+{u:04X}");
                    }
                } else {
                    out.extend(&*b);
                }
            }
        }
    }
}

struct Writer<'m, 'a> {
    m: &'m Model<'a>,
    /// sayılar kısaltılmaz, hakemin bilmediği özellikler yazılır
    exact: bool,
    next: u64,
    /// XCLIP sözlükleri ve süzgeçleri
    objects: Part,
    /// ARGB → ACI
    colors: HashMap<i32, i32>,
    written: usize,
}

impl<'a> Writer<'_, 'a> {
    fn part(&self) -> Part {
        Part(vec![], self.exact)
    }
    fn handle(&mut self) -> String {
        self.next += 1;
        format!("{:X}", self.next - 1)
    }

    /// En yakın ACI (kareli RGB uzaklığı; eşitlikte küçük numara).
    fn nearest(&mut self, argb: i32) -> i32 {
        *self.colors.entry(argb).or_insert_with(|| {
            let rgb = |c: i32| [c >> 16 & 255, c >> 8 & 255, c & 255];
            let a = rgb(argb);
            let dist = |i: &i32| rgb(aci(*i)).iter().zip(a).map(|(x, y)| (x - y) * (x - y)).sum::<i32>();
            (1..=255).min_by_key(dist).unwrap_or(7)
        })
    }

    // ------------------------------------------------------------------ tablolar

    fn layers(&mut self) -> (usize, Part) {
        let mut p = self.part();
        let mut seen = HashSet::new();
        for k in 0..self.m.layers.len() {
            let name = self.m.layer_name(k);
            if !seen.insert(name.to_uppercase()) {
                continue;
            }
            let l = &self.m.layers[k];
            p.record("LAYER", &self.handle(), LAYER_TABLE, "AcDbLayerTableRecord");
            p.s(2, &name);
            p.i(70, if l.locked { 4 } else { 0 } | (l.more.frozen && self.exact) as i32);
            let color = self.nearest(l.color);
            p.i(62, if l.visible { color } else { -color });
            p.s(6, &l.linetype.as_ref().map_or("Continuous".to_owned(), |t| self.m.linetype_name(t)));
            if l.more.no_plot || eq_ignore_case(&name, "Defpoints") {
                p.i(290, 0);
            }
            p.i(370, if l.lineweight >= 0 { l.lineweight } else { -3 });
            p.s(390, PLOT_STYLE);
            if l.more.transparency > 0 {
                p.s(1001, "AcCmTransparency");
                p.i(1071, opacity(l.more.transparency as i8));
            }
            if !l.more.description.is_empty() {
                p.s(1001, "AcAecLayerStandard");
                p.s(1000, "");
                p.s(1000, &l.more.description);
            }
        }
        if !seen.contains("0") {
            p.record("LAYER", &self.handle(), LAYER_TABLE, "AcDbLayerTableRecord");
            p.s(2, "0");
            p.i(70, 0);
            p.i(62, 7);
            p.s(6, "Continuous");
            p.i(370, -3);
            p.s(390, PLOT_STYLE);
            seen.insert("0".to_owned());
        }
        (seen.len(), p)
    }

    /// Genişletilmiş verisi yazılan öteki uygulamalar.
    fn apps(&mut self) -> Part {
        let mut p = self.part();
        let layers = &self.m.layers;
        let used = [
            ("AcCmTransparency", layers.iter().any(|l| l.more.transparency > 0)),
            ("AcAecLayerStandard", layers.iter().any(|l| !l.more.description.is_empty())),
        ];
        for (name, _) in used.into_iter().filter(|u| u.1) {
            p.record("APPID", &self.handle(), "3", "AcDbRegAppTableRecord");
            p.s(2, name);
            p.i(70, 0);
        }
        p
    }

    /// Kullanılan bloklar, iç içe olanlar dahil: (dosyadaki ad, içerik).
    fn blocks(&self) -> Vec<(String, Option<Space<'a>>)> {
        let mut used: Vec<String> = vec![];
        let mut have = HashSet::new();
        let mut names = |s: &Space<'a>, used: &mut Vec<String>| {
            let mut buf = vec![];
            for i in (s.start..s.end).filter(|i| matches!(s.table.get(*i).kind(), Kind::Insert | Kind::Dimension)) {
                self.m.convert(s, i, &mut buf);
                for e in buf.drain(..) {
                    let Shape::Insert { name, .. } = e.shape else { continue };
                    let key = name.to_uppercase();
                    if have.insert(key.clone()) {
                        used.push(key);
                    }
                }
            }
        };
        names(&self.m.space(), &mut used);
        if self.exact {
            // yerleşimi olmayan adlı tanım da dosyada kalır (blok kütüphanesi)
            let idle = self.m.doc.blocks().iter().filter(|b| !b.gone && !b.name.starts_with('*'));
            let idle: Vec<String> = idle.filter(|b| !used.contains(&b.name)).map(|b| b.name.clone()).collect();
            used.extend(idle);
        }
        let mut k = 0;
        while k < used.len() {
            if let Some(s) = self.m.block(&used[k]) {
                names(&s, &mut used);
            }
            k += 1;
        }
        let mut have = HashSet::new();
        used.into_iter().map(|src| (block_name(&src), self.m.block(&src))).filter(|b| have.insert(b.0.clone())).collect()
    }

    fn block(&mut self, p: &mut Part, name: &str, space: Option<Space<'a>>, owner: &str) {
        let edge = |w: &mut Self, p: &mut Part, kind: &str, class: &str| {
            p.s(0, kind);
            p.s(5, &w.handle());
            p.s(330, owner);
            p.s(100, "AcDbEntity");
            p.s(8, "0");
            p.s(100, class);
        };
        edge(self, p, "BLOCK", "AcDbBlockBegin");
        p.s(2, name);
        let defines = space.is_some_and(|s| self.exact && (s.start..s.end).any(|i| s.table.get(i).kind() == Kind::Attdef));
        p.i(70, if defines { 2 } else { 0 });
        p.xyz(10, &[0.0; 3]);
        p.s(3, name);
        p.s(1, "");
        if let Some(s) = space {
            self.space(p, &s, owner);
        }
        edge(self, p, "ENDBLK", "AcDbBlockEnd");
    }

    /// Standard, tablodakiler, sonra yazılarda geçip tabloda olmayanlar.
    fn styles(&mut self) -> (usize, Part) {
        let doc = self.m.doc;
        let plain = |name: &str| TextStyle { name: name.to_owned(), font: "txt".to_owned(), width: 1.0, ..TextStyle::default() };
        let mut out = vec![("STANDARD".to_owned(), plain("Standard"))];
        if let Some(s) = doc.styles.iter().find(|s| sym_key(&s.name) == "STANDARD") {
            out[0].1 = s.clone();
        }
        let mut have = HashSet::from(["STANDARD".to_owned()]);
        for s in &doc.styles {
            // hakem ham adı anahtar yapar: yasak karakterli stil iki kez yazılır
            let key = if doc.reduced { sym_key(&s.name) } else { sym_key(&sym_name(&s.name)) };
            if have.insert(key.clone()) {
                out.push((key, s.clone()));
            }
        }
        let names: Vec<_> = doc.blocks().iter().map(|b| b.name.as_str()).collect();
        let blocks = java_order(names.into_iter()).into_iter().filter_map(|n| self.m.block(n));
        let mut seen = HashSet::from([NameId::NONE]);
        let mut buf = vec![];
        for s in std::iter::once(self.m.space()).chain(blocks) {
            for i in s.start..s.end {
                let e = s.table.get(i);
                let id = match e.kind() {
                    Kind::Text | Kind::Attrib | Kind::Attdef => NameId(e.ints()[3] as u32),
                    Kind::MText => NameId(e.ints()[2] as u32),
                    _ => continue,
                };
                if seen.contains(&id) {
                    continue;
                }
                self.m.convert(&s, i, &mut buf);
                if buf.drain(..).next().is_some() {
                    seen.insert(id);
                    let name = sym_name(doc.name(id).unwrap_or(""));
                    let key = sym_key(&name);
                    if have.insert(key.clone()) {
                        out.push((key, plain(&name)));
                    }
                }
            }
        }
        let mut p = self.part();
        for (k, s) in &out {
            let standard = k == "STANDARD";
            let h = if standard { STANDARD.to_owned() } else { self.handle() };
            p.record("STYLE", &h, "5", "AcDbTextStyleTableRecord");
            p.s(2, &if standard { "Standard".to_owned() } else { sym_name(&s.name) });
            p.i(70, s.flags & 0x45);
            p.d(40, s.height);
            p.d(41, if s.width > 0.0 { s.width } else { 1.0 });
            p.d(50, s.oblique);
            p.i(71, s.generation);
            p.d(42, 2.5);
            p.s(3, if s.font.is_empty() { "txt" } else { &s.font });
            p.s(4, &s.big_font);
        }
        (out.len(), p)
    }

    fn linetypes(&mut self) -> (usize, Part) {
        let mut p = self.part();
        let mut have = HashSet::new();
        for l in &self.m.doc.line_type_records {
            if !have.insert(sym_key(&l.name)) {
                continue;
            }
            p.record("LTYPE", &self.handle(), "2", "AcDbLinetypeTableRecord");
            p.s(2, &sym_name(&l.name));
            p.i(70, 0);
            p.s(3, &l.description);
            p.i(72, 65);
            p.i(73, l.dashes.len() as i32);
            p.d(40, l.total);
            for (k, d) in l.dashes.iter().enumerate() {
                p.d(49, *d);
                let own = l.elements.get(k).filter(|e| e.flags & 2 != 0).and_then(|e| Some((e, e.text.as_deref()?)));
                let Some((e, text)) = own else {
                    p.i(74, 0);
                    continue;
                };
                p.i(74, e.flags & 3);
                p.i(75, 0);
                p.s(340, STANDARD);
                p.d(46, e.scale);
                p.d(50, e.rot);
                p.d(44, e.dx);
                p.d(45, e.dy);
                p.s(9, text);
            }
        }
        (have.len(), p)
    }

    // ------------------------------------------------------------------ nesneler

    fn space(&mut self, p: &mut Part, s: &Space<'a>, owner: &str) {
        // öznitelikler dosyada kendi yerleşiminden sonra gelir; yerleşim, öznitelikleri toplanınca yazılır
        let mut insert: Option<(Ent<'a>, Vec<Ent<'a>>)> = None;
        // yerleşimi yazılamayan öznitelik de yazılmaz
        let mut orphan = false;
        let mut buf = vec![];
        for i in s.start..s.end {
            self.m.convert(s, i, &mut buf);
            for e in buf.drain(..) {
                if e.tag.is_some() && (insert.is_some() || orphan) {
                    if let Some((_, a)) = &mut insert {
                        a.push(e);
                    }
                    continue;
                }
                let valid = e.is_valid();
                if let Shape::Insert { .. } = e.shape {
                    if let Some((e, a)) = insert.take() {
                        self.insert(p, &e, &a, owner);
                    }
                    orphan = !valid;
                    if valid {
                        insert = Some((e, vec![]));
                    }
                    continue;
                }
                if valid {
                    // sıra korunur: araya giren nesneden önce yerleşim yazılır, sonraki öznitelikleri de onundur
                    if let Some((e, a)) = insert.take() {
                        self.insert(p, &e, &a, owner);
                        orphan = true;
                    }
                    self.entity(p, &e, owner);
                }
            }
        }
        if let Some((e, a)) = insert {
            self.insert(p, &e, &a, owner);
        }
    }

    /// Nesnenin ortak başlığı; dönüş: tanıtıcısı.
    fn head(&mut self, p: &mut Part, e: &Ent, owner: &str, kind: &str, class: &str, dict: Option<&str>) -> String {
        let h = self.handle();
        p.s(0, kind);
        p.s(5, &h);
        if let Some(d) = dict {
            p.s(102, "{ACAD_XDICTIONARY");
            p.s(360, d);
            p.s(102, "}");
        }
        p.s(330, owner);
        p.s(100, "AcDbEntity");
        p.s(8, &self.layer(e));
        self.color(p, e);
        if e.lineweight >= 0 || self.exact && e.lineweight != -1 {
            p.i(370, e.lineweight);
        }
        if e.linetype != NameId::NONE {
            p.s(6, &self.m.linetype_name(self.m.doc.name(e.linetype).unwrap_or("")));
        }
        if (e.linetype_scale - 1.0).abs() > 1e-9 && e.linetype_scale > 0.0 {
            p.d(48, e.linetype_scale);
        }
        p.s(100, class);
        self.written += 1;
        h
    }
    fn layer(&self, e: &Ent) -> String {
        self.m.layer_name(self.m.layer(e.layer))
    }
    fn color(&mut self, p: &mut Part, e: &Ent) {
        match e.color {
            Color::ByLayer => {}
            Color::ByBlock => p.i(62, 0),
            Color::Rgb(c) => {
                let c = self.nearest(c);
                p.i(62, c);
            }
        }
    }
    fn style(&self, id: NameId) -> String {
        self.m.doc.name(id).map_or("Standard".to_owned(), sym_name)
    }

    fn entity(&mut self, p: &mut Part, e: &Ent, owner: &str) {
        let n = e.n();
        match &e.shape {
            Shape::Point => {
                self.head(p, e, owner, "POINT", "AcDbPoint", None);
                p.xyz(10, &e.p[..if e.point.is_some_and(|i| i.flat) { 2 } else { 3 }]);
            }
            Shape::Line => {
                self.head(p, e, owner, "LINE", "AcDbLine", None);
                p.xyz(10, &e.p[..3]);
                p.xyz(11, &e.p[3..6]);
            }
            Shape::Circle { r } => {
                self.head(p, e, owner, "CIRCLE", "AcDbCircle", None);
                p.xyz(10, &e.p);
                p.d(40, *r);
            }
            Shape::Arc { r, start, end } => {
                self.head(p, e, owner, "ARC", "AcDbCircle", None);
                p.xyz(10, &e.p);
                p.d(40, *r);
                p.s(100, "AcDbArc");
                p.d(50, *start);
                p.d(51, *end);
            }
            Shape::Text(t) => self.text(p, e, t, owner),
            Shape::Face => {
                self.head(p, e, owner, "3DFACE", "AcDbFace", None);
                for k in 0..4 {
                    p.xyz(10 + k as i32, &e.p[3 * k.min(n - 1)..][..3]);
                }
            }
            Shape::Path { solid: true, .. } if n == 4 => {
                self.head(p, e, owner, "SOLID", "AcDbTrace", None);
                for (k, q) in [0, 1, 3, 2].into_iter().enumerate() {
                    p.xyz(10 + k as i32, &e.p[3 * q..][..3]);
                }
            }
            Shape::Path { closed, bulge, width, widths, .. } => {
                let z = e.z(0);
                if (0..n).all(|k| (e.z(k) - z).abs() < 1e-9) {
                    self.head(p, e, owner, "LWPOLYLINE", "AcDbPolyline", None);
                    p.i(90, n as i32);
                    p.i(70, *closed as i32);
                    if *width > 0.0 {
                        p.d(43, *width);
                    }
                    if z != 0.0 {
                        p.d(38, z);
                    }
                    for k in 0..n {
                        p.xyz(10, &e.p[3 * k..][..2]);
                        if widths.len() == 2 * n {
                            p.d(40, widths[2 * k]);
                            p.d(41, widths[2 * k + 1]);
                        }
                        if let Some(b) = bulge.get(k).filter(|b| **b != 0.0) {
                            p.d(42, *b);
                        }
                    }
                } else {
                    let h = self.head(p, e, owner, "POLYLINE", "AcDb3dPolyline", None);
                    p.i(66, 1);
                    p.xyz(10, &[0.0; 3]);
                    p.i(70, 8 | *closed as i32);
                    self.own(p, e, None);
                    let layer = self.layer(e);
                    let child = |w: &mut Self, p: &mut Part, kind: &str| {
                        p.s(0, kind);
                        p.s(5, &w.handle());
                        p.s(330, &h);
                        p.s(100, "AcDbEntity");
                        p.s(8, &layer);
                    };
                    for q in e.p.chunks_exact(3) {
                        child(self, p, "VERTEX");
                        p.s(100, "AcDbVertex");
                        p.s(100, "AcDb3dPolylineVertex");
                        p.xyz(10, q);
                        p.i(70, 32);
                    }
                    return child(self, p, "SEQEND");
                }
            }
            Shape::Ellipse { axis, ratio, t } => {
                self.head(p, e, owner, "ELLIPSE", "AcDbEllipse", None);
                p.xyz(10, &e.p);
                p.xyz(11, axis);
                p.xyz(210, &[0.0, 0.0, 1.0]);
                p.d(40, *ratio);
                p.d(41, t[0]);
                p.d(42, t[1]);
            }
            Shape::Curve { curve: c, closed } => {
                self.head(p, e, owner, "SPLINE", "AcDbSpline", None);
                let weighted = c.ctrl.iter().any(|q| q[3] != 1.0);
                p.xyz(210, &[0.0, 0.0, 1.0]);
                p.i(70, *closed as i32 | if weighted { 4 } else { 0 });
                p.i(71, c.degree as i32);
                p.i(72, c.knots.len() as i32);
                p.i(73, c.ctrl.len() as i32);
                p.i(74, 0);
                p.d(42, 1e-7);
                p.d(43, 1e-7);
                c.knots.iter().for_each(|k| p.d(40, *k));
                if weighted {
                    c.ctrl.iter().for_each(|q| p.d(41, q[3]));
                }
                c.ctrl.iter().for_each(|q| p.xyz(10, &q[..3]));
            }
            Shape::Ray { d, both } => {
                let (kind, class) = if *both { ("XLINE", "AcDbXline") } else { ("RAY", "AcDbRay") };
                self.head(p, e, owner, kind, class, None);
                p.xyz(10, &e.p);
                p.xyz(11, d);
            }
            Shape::Hatch { hatch: Some(h), tf, .. } if !h.loops.is_empty() => {
                self.head(p, e, owner, "HATCH", "AcDbHatch", None);
                hatch(p, h, tf, e.z(0));
            }
            Shape::Hatch { outline, .. } => {
                // tanımı çözülemeyen tarama: sınır çizgileri
                for w in outline.windows(4).step_by(2).filter(|w| !w[0].is_nan() && !w[2].is_nan()) {
                    self.head(p, e, owner, "LINE", "AcDbLine", None);
                    p.xyz(10, &[w[0], w[1], 0.0]);
                    p.xyz(11, &[w[2], w[3], 0.0]);
                }
                return;
            }
            Shape::Insert { .. } => return,
        }
        self.own(p, e, None);
    }

    fn insert(&mut self, p: &mut Part, e: &Ent, attribs: &[Ent], owner: &str) {
        let Shape::Insert { name, sx, sy, rot, clip } = &e.shape else { return };
        let polygon = clip.as_deref().and_then(clip_polygon);
        let dict = polygon.map(|_| self.handle());
        let h = self.head(p, e, owner, "INSERT", "AcDbBlockReference", dict.as_deref());
        if !attribs.is_empty() {
            p.i(66, 1);
        }
        if let (Some(c), Some(dict)) = (polygon, &dict) {
            self.clip(&h, dict, c);
        }
        p.s(2, &block_name(name));
        p.xyz(10, &e.p);
        p.d(41, if *sx != 0.0 { *sx } else { 1.0 });
        p.d(42, if *sy != 0.0 { *sy } else { 1.0 });
        p.d(43, 1.0);
        if *rot != 0.0 {
            p.d(50, *rot);
        }
        self.own(p, e, clip.as_deref());
        if attribs.is_empty() {
            return;
        }
        for a in attribs {
            let Shape::Text(t) = &a.shape else { continue };
            p.s(0, "ATTRIB");
            p.s(5, &self.handle());
            p.s(330, &h);
            p.s(100, "AcDbEntity");
            p.s(8, &self.layer(a));
            self.color(p, a);
            p.s(100, "AcDbText");
            self.text_body(p, a, t);
            p.s(100, "AcDbAttribute");
            p.s(2, &attribute_tag(a.tag.and_then(|t| self.m.doc.name(t)).unwrap_or("")));
            p.i(70, t.flags);
            if t.v_align != 0 {
                p.i(74, t.v_align);
            }
            self.own(p, a, None);
        }
        p.s(0, "SEQEND");
        p.s(5, &self.handle());
        p.s(330, &h);
        p.s(100, "AcDbEntity");
        p.s(8, &self.layer(e));
    }

    /// AutoCAD'in XCLIP yapısı: yerleşimin sözlüğü → ACAD_FILTER → SPATIAL → SPATIAL_FILTER (blok koordinatında sınır).
    fn clip(&mut self, insert: &str, dict: &str, c: &[f64]) {
        let (filters, filter) = (self.handle(), self.handle());
        let o = &mut self.objects;
        for (h, owner, key, value) in [(dict, insert, "ACAD_FILTER", &filters), (&filters, dict, "SPATIAL", &filter)] {
            o.s(0, "DICTIONARY");
            o.s(5, h);
            o.s(330, owner);
            o.s(100, "AcDbDictionary");
            o.i(280, 1);
            o.i(281, 1);
            o.s(3, key);
            o.s(360, value);
        }
        o.s(0, "SPATIAL_FILTER");
        o.s(5, &filter);
        o.s(102, "{ACAD_REACTORS");
        o.s(330, &filters);
        o.s(102, "}");
        o.s(330, &filters);
        o.s(100, "AcDbFilter");
        o.s(100, "AcDbSpatialFilter");
        o.i(70, (c.len() / 2) as i32);
        c.chunks_exact(2).for_each(|q| o.xyz(10, q));
        o.xyz(210, &[0.0, 0.0, 1.0]);
        o.xyz(11, &[0.0; 3]);
        for (code, v) in [(71, 1), (72, 0), (73, 0)] {
            o.i(code, v);
        }
        for _ in 0..2 {
            [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0].iter().for_each(|v| o.d(40, *v));
        }
    }

    /// Genişletilmiş veri: saydamlık, kullanıcı alanları, nokta adı ve kodu, kırpma sınırı.
    fn own(&mut self, p: &mut Part, e: &Ent, clip: Option<&[f64]>) {
        let named = e.point.filter(|i| i.is_named());
        if e.transparency.is_none() && e.data.is_empty() && clip.is_none() && named.is_none() {
            return;
        }
        p.s(1001, APP);
        if let Some(t) = e.transparency {
            p.i(1071, opacity(t));
        }
        let names = named.into_iter().flat_map(|i| pegax_model::export::POINT_FIELDS.into_iter().zip([i.name, i.code]));
        for (k, v) in names.filter(|f| !f.1.is_empty()).chain(e.data.iter().map(|(k, v)| (k.as_str(), v.as_str()))) {
            p.s(1000, &format!("{k}={v}"));
        }
        if let Some(c) = clip {
            p.s(1000, "XCLIP");
            for q in c.chunks_exact(2) {
                p.xyz(1010, q);
            }
        }
    }

    fn text(&mut self, p: &mut Part, e: &Ent, t: &Text, owner: &str) {
        if t.mtext.is_some() {
            self.head(p, e, owner, "MTEXT", "AcDbMText", None);
            self.mtext(p, e, t);
        } else if let Some((tag, prompt)) = t.define {
            self.head(p, e, owner, "ATTDEF", "AcDbText", None);
            self.text_body(p, e, t);
            p.s(100, "AcDbAttributeDefinition");
            p.s(3, prompt);
            p.s(2, &attribute_tag(tag));
            p.i(70, t.flags);
            if t.v_align != 0 {
                p.i(74, t.v_align);
            }
        } else {
            self.head(p, e, owner, "TEXT", "AcDbText", None);
            self.text_body(p, e, t);
            p.s(100, "AcDbText");
            if t.v_align != 0 {
                p.i(73, t.v_align);
            }
        }
        self.own(p, e, None);
    }

    /// TEXT, ATTRIB ve ATTDEF'in ortak gövdesi.
    fn text_body(&self, p: &mut Part, e: &Ent, t: &Text) {
        let aligned = t.h_align != 0 || t.v_align != 0;
        p.xyz(10, &t.first.filter(|_| aligned).unwrap_or([e.x(0), e.y(0), e.z(0)]));
        p.d(40, if t.height > 0.0 { t.height } else { 1.0 });
        p.s(1, &t.text);
        if t.rot != 0.0 {
            p.d(50, t.rot);
        }
        if t.width_factor > 0.0 && (t.width_factor - 1.0).abs() > 1e-9 {
            p.d(41, t.width_factor);
        }
        if t.oblique.abs() > 1e-9 {
            p.d(51, t.oblique);
        }
        p.s(7, &self.style(t.style));
        if t.h_align != 0 {
            p.i(72, t.h_align);
        }
        if aligned {
            p.xyz(11, &e.p[..3]);
        }
    }

    /// Biçim kodlu metin 250 karakterlik parçalar halinde yazılır (3 … 3, 1).
    fn mtext(&self, p: &mut Part, e: &Ent, t: &Text) {
        let Some(m) = &t.mtext else { return };
        p.xyz(10, &e.p[..3]);
        p.d(40, if t.height > 0.0 { t.height } else { 1.0 });
        if m.width > 0.0 {
            p.d(41, m.width);
        }
        p.i(71, m.attach.clamp(1, 9));
        p.i(72, 1);
        let mut raw = m.raw.replace('\r', "").replace('\n', "\\P");
        if self.exact {
            raw = raw.replace('\t', "^I");
        }
        let mut rest = raw.as_str();
        // parça UTF-16 birimiyle ölçülür (hakem)
        while rest.encode_utf16().count() > 250 {
            let mut units = 0;
            let cut = rest.char_indices().find(|(_, c)| {
                units += c.len_utf16();
                units > 250
            });
            let (a, b) = rest.split_at(cut.map_or(rest.len(), |c| c.0));
            p.s(3, a);
            rest = b;
        }
        p.s(1, rest);
        p.s(7, &self.style(t.style));
        let a = to_radians(t.rot);
        p.xyz(11, &[cos(a), sin(a), 0.0]);
        if (m.line_spacing - 1.0).abs() > 1e-6 && m.line_spacing > 0.0 {
            p.i(73, 1);
            p.d(44, m.line_spacing);
        }
    }
}

/// Etikette boşluk olmaz.
fn attribute_tag(s: &str) -> String {
    sym_name(s).replace(' ', "_")
}

/// DXF 440 değeri; R2000'de kod olmadığından genişletilmiş veride 1071 ile durur.
fn opacity(v: i8) -> i32 {
    match v {
        BY_BLOCK => 0x0100_0000,
        v => 0x0200_0000 | (255.0 - v as f64 * 2.55).round() as i32,
    }
}

/// Kapanış tekrarı atılır; en az iki köşe (iki köşe: dikdörtgen).
fn clip_polygon(c: &[f64]) -> Option<&[f64]> {
    let c = match c {
        [x0, y0, .., x1, y1] if c.len() >= 6 && x0 == x1 && y0 == y1 => &c[..c.len() - 2],
        _ => c,
    };
    (c.len() >= 4 && c.iter().all(|v| v.is_finite())).then_some(c)
}

/// Sınırlar çoklu çizgi yolu olarak; desen adı, açı, ölçek ve desen çizgileri.
fn hatch(p: &mut Part, h: &Hatch, t: &Affine, z: f64) {
    p.xyz(10, &[0.0, 0.0, z]);
    p.xyz(210, &[0.0, 0.0, 1.0]);
    let name = match trim(&h.name) {
        "" if h.solid => "SOLID",
        "" => "USER",
        n => n,
    };
    p.s(2, &sym_name(name));
    p.i(70, h.solid as i32);
    p.i(71, 0);
    p.i(91, h.loops.len() as i32);
    for (l, flags) in h.loops.iter().zip(&h.loop_flags) {
        let mut n = l.len() / 2;
        if n >= 2 && l[0] == l[2 * n - 2] && l[1] == l[2 * n - 1] {
            n -= 1;
        }
        p.i(92, 2 | flags & 0x1D);
        p.i(72, 0);
        p.i(73, 1);
        p.i(93, n as i32);
        l[..2 * n].chunks_exact(2).for_each(|q| p.xyz(10, &[t.x(q[0], q[1]), t.y(q[0], q[1])]));
        p.i(97, 0);
    }
    p.i(75, h.style);
    p.i(76, h.kind);
    if !h.solid {
        let (scale, rot) = (det(t).abs().sqrt(), to_degrees(atan2(t.b, t.a)));
        p.d(52, h.angle + rot);
        p.d(41, h.scale * scale);
        p.i(77, 0);
        p.i(78, h.lines.len() as i32);
        for l in &h.lines {
            p.d(53, l[0] + rot);
            p.d(43, t.x(l[1], l[2]));
            p.d(44, t.y(l[1], l[2]));
            p.d(45, t.a * l[3] + t.c * l[4]);
            p.d(46, t.b * l[3] + t.d * l[4]);
            p.i(79, l.len() as i32 - 5);
            l[5..].iter().for_each(|d| p.d(49, d * scale));
        }
    }
    p.i(98, 0);
    if let Some(c) = h.grad_color {
        for (code, v) in [(450, 1), (451, 0), (452, 1), (453, 1)] {
            p.i(code, v);
        }
        for (code, v) in [(460, 0.0), (461, 0.0), (462, 1.0), (463, 0.0)] {
            p.d(code, v);
        }
        p.i(421, c & 0xFF_FFFF);
        p.s(470, "LINEAR");
    }
}
