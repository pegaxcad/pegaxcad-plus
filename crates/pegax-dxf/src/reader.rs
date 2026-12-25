//! Kayıtlardan belge kurma.

use crate::record::{extra, Rec, Val};
use pegax_geom::arc::arc_points;
use pegax_model::color::{aci, true_color};
use pegax_model::document::{Common, Datum, LayerMore, BY_BLOCK, FLAG_DERIVED, FLAG_HIDDEN, FLAG_PAPER};
use pegax_model::export::POINT_FIELDS;
use pegax_model::hatch::Hatch;
use pegax_model::mtext::parse_f64;
use pegax_model::text::{eq_ignore_case, sym_key, trim};
use pegax_model::{Block, Document, EntityTable, Kind, Layer, LayerState, LineType, LineTypeElement, LineTypeRecord, NameId, TextStyle};
use std::collections::HashMap;

/// Hatalı dosyada belleği koruyan sınırlar (hakemle aynı).
const MAX_LOOPS: i32 = 500;
const MAX_LOOP_ITEMS: i32 = 100_000;

#[derive(Default)]
pub struct Reader {
    doc: Document,
    section: String,
    /// açık blok tanımı: ad (yoksa içerik ulaşılamaz), taban, ilk nesne
    block: Option<(Option<String>, [f64; 2], u32)>,
    /// açık blok dinamik
    dynamic: bool,
    /// ENTITIES bölümündeki kayıt sırası
    index: u32,
    /// VERTEX'leri beklenen POLYLINE
    poly: Option<Poly>,
    // XCLIP: INSERT → sözlük → sözlük "ACAD_FILTER" → "SPATIAL" → SPATIAL_FILTER (OBJECTS bölümü dosya sonundadır)
    clips: Vec<PendingClip>,
    dicts: HashMap<String, Vec<(String, String)>>,
    filters: HashMap<String, Option<Vec<f64>>>,
}

struct Poly {
    in_block: bool,
    common: Common,
    source: u32,
    ints: [i32; 3],
    elevation: f64,
    vflags: Vec<i32>,
    faces: Vec<i32>,
    own: Own,
}

/// Nesnenin hakemin bilmediği özellikleri: saydamlık ve kullanıcı alanları.
struct Own {
    transparency: Option<i8>,
    data: Vec<Datum>,
}
impl Own {
    fn of(r: &Rec) -> Own {
        let mut mine = false;
        let own = |(c, v): (i32, Val)| {
            if c == 1001 {
                mine = trim(v.str()) == "PEGAXCAD";
            }
            let pair = (c == extra::DATA || c == 1000 && mine).then(|| v.str().split_once('=')).flatten()?;
            Some((pair.0.to_owned(), pair.1.to_owned()))
        };
        let data = r.iter().filter_map(own).collect();
        // R2000'de 440 yoktur; bu program saydamlığı genişletilmiş veriye yazar
        let transparency =
            if r.has(440) { percent(r.int(440)) } else { xdata(r, "PEGAXCAD", 1071).and_then(|v| v.int()).and_then(percent) };
        Own { transparency, data }
    }
    /// Bu programın yazdığı nokta adı ve kodu; kullanıcı alanlarından çıkarılır.
    fn point(&mut self) -> [String; 2] {
        POINT_FIELDS.map(|f| self.data.iter().position(|d| d.0 == f).map_or(String::new(), |k| self.data.remove(k).1))
    }
    fn put(self, t: &mut EntityTable, id: u32) {
        if let Some(v) = self.transparency {
            t.set_transparency(id, v);
        }
        if !self.data.is_empty() {
            t.set_data(id, self.data);
        }
    }
}

struct PendingClip {
    in_block: bool,
    ent: u32,
    dict: Option<String>,
    /// PegaXCAD'in kendi kaydettiği sınır
    own: Option<Vec<f64>>,
}

impl Reader {
    pub fn feed(&mut self, r: &Rec) {
        let model = self.section == "ENTITIES";
        match r.kind {
            "SECTION" | "ENDSEC" | "EOF" => {
                self.close_poly();
                if r.kind != "ENDSEC" {
                    let next = r.upper(2).unwrap_or_default();
                    // "0" katmanı tablo katmanlarından sonra gelir
                    if r.kind == "EOF" || matches!(next.as_str(), "BLOCKS" | "ENTITIES" | "OBJECTS") {
                        self.doc.ensure_layer0();
                    }
                    if r.kind == "SECTION" {
                        if next == "HEADER" {
                            self.header(r);
                        }
                        self.section = next;
                    }
                } else {
                    self.section.clear();
                }
                return;
            }
            _ => {}
        }
        if model {
            let i = self.index;
            self.index += 1;
            self.entity(r, false, i);
            return;
        }
        match (self.section.as_str(), r.kind) {
            ("TABLES", "LTYPE") => self.line_type(r),
            ("TABLES", "LAYER") => self.layer(r),
            ("TABLES", "STYLE") => self.style(r),
            ("BLOCKS", "BLOCK") => {
                self.close_block();
                let name = r.s(2).or(r.s(3)).map(|n| trim(n).to_uppercase());
                self.dynamic = r.has(extra::DYNAMIC);
                self.block = Some((name, [r.d(10), r.d(20)], self.doc.block_entities.len() as u32));
            }
            ("BLOCKS", "ENDBLK") => self.close_block(),
            ("BLOCKS", _) if self.block.is_some() => self.entity(r, true, 0),
            ("OBJECTS", "DICTIONARY" | "ACDBDICTIONARYWDFLT") => self.dictionary(r),
            ("OBJECTS", "SPATIAL_FILTER") => {
                if let Some(h) = r.upper(5) {
                    self.filters.insert(h, clip_polygon(r));
                }
            }
            _ => {}
        }
    }

    pub fn finish(mut self) -> Document {
        self.close_poly();
        self.close_block();
        self.doc.ensure_layer0();
        for c in std::mem::take(&mut self.clips) {
            let find = |dict: &String, name: &str| self.dicts.get(dict)?.iter().find(|(n, _)| n == name).map(|(_, h)| h);
            let clip = c
                .dict
                .as_ref()
                .and_then(|d| find(d, "ACAD_FILTER"))
                .and_then(|d| find(d, "SPATIAL"))
                .and_then(|h| self.filters.get(h)?.clone())
                .or(c.own);
            if let Some(p) = clip {
                table(&mut self.doc, c.in_block).set_clip(c.ent, p);
            }
        }
        self.doc
    }

    fn header(&mut self, r: &Rec) {
        for (k, (c, v)) in r.iter().enumerate() {
            let Some(next) = r.vals.get(k + 1).filter(|_| c == 9) else { continue };
            match trim(v.str()).to_uppercase().as_str() {
                "$LTSCALE" => {
                    if let Some(s) = next.real().filter(|s| *s > 1e-9 && *s < 1e7) {
                        self.doc.linetype_scale = s;
                    }
                }
                "$PLINEGEN" => self.doc.plinegen = trim(next.str()) == "1",
                _ => {}
            }
        }
    }

    fn line_type(&mut self, r: &Rec) {
        if let Some(name) = r.name(2).filter(|n| !["", "ByLayer", "ByBlock", "Continuous"].iter().any(|b| eq_ignore_case(n, b))) {
            let l = LineTypeRecord {
                name: name.to_owned(),
                description: r.s(3).unwrap_or("").to_owned(),
                total: r.d(40),
                dashes: r.iter().filter(|(c, _)| *c == 49).map(|(_, v)| v.real().unwrap_or(0.0)).collect(),
                elements: vec![],
            };
            put(&mut self.doc.line_type_records, l, |l| &l.name);
        }
        let Some(name) = r.upper(2) else { return };
        if matches!(name.as_str(), "CONTINUOUS" | "BYLAYER" | "BYBLOCK") {
            return;
        }
        // her öğe 49 ile başlar; ondan önceki alanlar atılır
        let blank = || LineTypeElement { len: f64::NAN, flags: 0, scale: 1.0, rot: 0.0, dx: 0.0, dy: 0.0, text: None };
        let mut els = vec![];
        let mut cur = blank();
        for (c, v) in r.iter() {
            let d = |def| v.real().unwrap_or(def);
            match c {
                49 => {
                    let prev = std::mem::replace(&mut cur, blank());
                    if !prev.len.is_nan() {
                        els.push(prev);
                    }
                    cur.len = d(0.0);
                }
                74 => cur.flags = v.int().unwrap_or(0),
                46 => cur.scale = d(1.0),
                50 => cur.rot = d(0.0),
                44 => cur.dx = d(0.0),
                45 => cur.dy = d(0.0),
                9 => cur.text = Some(v.str().to_owned()),
                _ => {}
            }
        }
        if !cur.len.is_nan() {
            els.push(cur);
        }
        if els.iter().any(|e| e.flags & 2 != 0 && e.text.is_some()) {
            let key = sym_key(&name);
            self.doc.line_type_records.iter_mut().filter(|l| sym_key(&l.name) == key).for_each(|l| l.elements.clone_from(&els));
        }
        let total = els.iter().fold(0.0, |s, e| s + e.len.abs());
        if els.len() >= 2 && total > 1e-12 && els.iter().any(|e| e.len < 0.0) {
            self.doc.set_line_type(LineType { name, total, elements: els });
        }
    }

    fn style(&mut self, r: &Rec) {
        let Some(name) = r.name(2).filter(|n| !n.is_empty()) else { return };
        let s = TextStyle {
            name: name.to_owned(),
            font: r.name(3).unwrap_or("").to_owned(),
            big_font: r.name(4).unwrap_or("").to_owned(),
            height: r.d(40),
            width: r.d_or(41, 1.0),
            oblique: r.d(50),
            flags: r.int(70),
            generation: r.int(71),
        };
        put(&mut self.doc.styles, s, |s| &s.name);
    }

    fn layer(&mut self, r: &Rec) {
        let Some(name) = r.name(2) else { return };
        let c = r.int_or(62, 7);
        let frozen = r.int(70) & 1 != 0;
        let k = self.doc.layer_or_insert(name, || Layer {
            name: name.to_owned(),
            color: true_color_of(r).map_or_else(|| aci(c.wrapping_abs()), true_color),
            visible: c >= 0 && !frozen,
            lineweight: -3,
            saved: LayerState::default(),
            linetype: None,
            locked: false,
            more: LayerMore::default(),
        });
        let l = &mut self.doc.layers[k];
        l.locked = r.int(70) & 4 != 0;
        // katman tabloda iki kez geçiyorsa biri donuksa donuktur
        l.more.frozen |= frozen;
        l.more.off = c < 0;
        l.more.no_plot = r.has(290) && r.int(290) == 0;
        l.more.transparency = xdata(r, "AcCmTransparency", 1071).and_then(|v| v.int()).and_then(percent).map_or(0, |v| v.max(0) as u8);
        l.more.description = xdata(r, "AcAecLayerStandard", 1000).map_or(String::new(), |v| trim(v.str()).to_owned());
        if let Some(w) = lineweight(r) {
            (l.lineweight, l.saved.lineweight) = (w, w);
        } else if r.has(extra::LAYER_LINEWEIGHT) {
            l.saved.lineweight = r.int(extra::LAYER_LINEWEIGHT);
        }
        l.saved.color = true_color_of(r).map_or_else(|| aci(c.wrapping_abs().clamp(1, 255)), true_color);
        l.saved.visible = c >= 0 && !frozen;
        if let Some(t) = r.name(6) {
            l.linetype = Some(t.to_owned());
        }
    }

    fn dictionary(&mut self, r: &Rec) {
        let Some(h) = r.upper(5) else { return };
        let mut entries = vec![];
        for (k, (c, v)) in r.iter().enumerate() {
            let n = trim(v.str()).to_uppercase();
            if c == 3 && matches!(n.as_str(), "ACAD_FILTER" | "SPATIAL") {
                if let Some(j) = (k + 1..r.codes.len()).find(|j| matches!(r.codes[*j], 350 | 360)) {
                    entries.push((n, trim(r.vals[j].str()).to_uppercase()));
                }
            }
        }
        self.dicts.insert(h, entries);
    }

    fn close_block(&mut self) {
        self.close_poly();
        if let Some((Some(name), base, start)) = self.block.take() {
            let end = self.doc.block_entities.len() as u32;
            self.doc.set_block(Block { dynamic: self.dynamic, ..Block::new(name, base, start..end) });
        }
    }

    fn close_poly(&mut self) {
        let Some(p) = self.poly.take() else { return };
        let t = table(&mut self.doc, p.in_block);
        p.ints.iter().chain(&p.vflags).chain(&p.faces).for_each(|v| t.push_i(*v));
        let id = t.finish(Kind::Polyline, &p.common, p.source);
        p.own.put(t, id);
    }

    fn common(&mut self, r: &Rec) -> Common {
        let normal = [r.d(210), r.d(220), r.d_or(230, 1.0)];
        Common {
            layer: r.name(8).map_or(NameId::NONE, |n| self.doc.intern(n)),
            color: r.int_or(62, 256),
            true_color: true_color_of(r).map(|c| c as u32 & 0xFF_FFFF),
            lineweight: lineweight(r),
            linetype: r.name(6).map_or(NameId::NONE, |n| self.doc.intern(n)),
            linetype_scale: Some(r.d_or(48, 1.0)).filter(|s| *s > 1e-9).unwrap_or(1.0),
            flags: if r.int(67) == 1 { FLAG_PAPER } else { 0 }
                | if r.int(60) == 1 { FLAG_HIDDEN } else { 0 }
                | if r.has(extra::DERIVED) { FLAG_DERIVED } else { 0 },
            normal,
            elevation: if r.kind == "LWPOLYLINE" { r.d(38) } else { r.d(30) },
        }
    }

    fn entity(&mut self, r: &Rec, in_block: bool, source: u32) {
        if self.poly.is_some() {
            match r.kind {
                "VERTEX" => return self.vertex(r),
                "SEQEND" => return self.close_poly(),
                _ => self.close_poly(),
            }
        }
        let kind = Kind::from_dxf(r.kind);
        let common = self.common(r);
        if kind == Kind::Polyline {
            let ints = [r.int(70), r.int(71), r.int(72)];
            self.poly = Some(Poly { in_block, common, source, ints, elevation: r.d(30), vflags: vec![], faces: vec![], own: Own::of(r) });
            return;
        }
        let text = matches!(kind, Kind::Text | Kind::Attrib | Kind::MText | Kind::Attdef);
        let style = r.name(7).or(r.name(extra::STYLE)).filter(|s| text && !s.is_empty()).map_or(NameId::NONE, |s| self.doc.intern(s));
        let tag =
            if kind == Kind::Attrib { r.name(2) } else { r.name(extra::TAG).filter(|_| kind != Kind::Attdef) }.map(|s| self.doc.intern(s));
        let mut own = Own::of(r);
        let point = if kind == Kind::Point { own.point() } else { Default::default() };
        let t = table(&mut self.doc, in_block);
        geometry(kind, r, t, style, &point);
        let id = t.finish(kind, &common, source);
        match kind {
            Kind::Hatch => {
                let h = parse_hatch(r);
                // kaydedilen dosyada sınır ham noktalarıyla durur; çoğu taramada döngülerden türetilebilir
                let raw = outline(r);
                let derived = h.as_ref().map(Hatch::outline);
                if derived.is_none_or(|d| d.len() != raw.len() || d.iter().zip(&raw).any(|(a, b)| a.to_bits() != b.to_bits())) {
                    t.set_outline(id, raw);
                }
                if let Some(h) = h {
                    t.set_hatch(id, h);
                }
            }
            Kind::LwPolyline if r.d(43) > 0.0 => t.set_width(id, r.d(43)),
            Kind::LwPolyline => {
                if let Some(w) = widths(r) {
                    t.set_widths(id, w);
                }
            }
            _ => {}
        }
        if let Some(tag) = tag {
            t.set_tag(id, tag);
        }
        if let Some(z) = r.name(extra::ELEVATION).and_then(|z| z.parse().ok()).filter(|z: &f64| z.is_finite()) {
            t.set_elevation(id, z);
        }
        own.put(t, id);
        if kind == Kind::Insert {
            let dict = xdictionary(r);
            let own = clip_from_xdata(r);
            if dict.is_some() || own.is_some() {
                self.clips.push(PendingClip { in_block, ent: id, dict, own });
            }
        }
    }

    fn vertex(&mut self, r: &Rec) {
        let Some(p) = &mut self.poly else { return };
        // 2B çoklu çizgide köşenin kotu yazılmamışsa nesneninki geçerlidir
        let z = r.d_or(30, if p.ints[0] & (8 | 16 | 64) == 0 && !r.has(30) { p.elevation } else { 0.0 });
        table(&mut self.doc, p.in_block).push_fs(&[r.d(10), r.d(20), z, r.d(42)]);
        p.vflags.push(r.int(70));
        if p.ints[0] & 64 != 0 {
            p.faces.extend([71, 72, 73, 74].map(|c| r.int(c)));
        }
    }
}

fn table(doc: &mut Document, in_block: bool) -> &mut EntityTable {
    if in_block {
        &mut doc.block_entities
    } else {
        &mut doc.entities
    }
}

/// Tabloya kayıt ekler; aynı adlı kayıt varsa yerinde değişir.
fn put<T>(list: &mut Vec<T>, v: T, name: impl Fn(&T) -> &str) {
    let key = sym_key(name(&v));
    match list.iter_mut().find(|x| sym_key(name(x)) == key) {
        Some(x) => *x = v,
        None => list.push(v),
    }
}

/// Köşe köşe yazılmış genişlikler; hepsi sıfırsa yok.
fn widths(r: &Rec) -> Option<Vec<f64>> {
    let own: Vec<f64> = r.iter().filter(|(c, _)| *c == extra::WIDTH).filter_map(|(_, v)| v.real()).collect();
    if !own.is_empty() {
        return Some(own);
    }
    if !r.has(40) && !r.has(41) {
        return None;
    }
    let mut w: Vec<f64> = vec![];
    for (c, v) in r.iter() {
        let (n, v) = (w.len(), v.real().filter(|v| *v > 0.0).unwrap_or(0.0));
        match c {
            10 => w.extend([0.0; 2]),
            40 if n > 0 => w[n - 2] = v,
            41 if n > 0 => w[n - 1] = v,
            _ => {}
        }
    }
    w.iter().any(|w| *w > 0.0).then_some(w)
}

/// Taramanın bütün 10/20 değerleri; döngüler arasında NaN çifti.
fn outline(r: &Rec) -> Vec<f64> {
    let mut v = vec![];
    let mut first = true;
    for (c, x) in r.iter() {
        match c {
            92 if std::mem::take(&mut first) => {}
            92 => v.extend([f64::NAN; 2]),
            10 | 20 => v.push(x.real().unwrap_or(0.0)),
            _ => {}
        }
    }
    v
}

/// Türe özgü veriler; düzen [`Kind`] belgesindedir.
fn geometry(kind: Kind, r: &Rec, t: &mut EntityTable, style: NameId, point: &[String; 2]) {
    let doubles = |t: &mut EntityTable, codes: &[i32]| codes.iter().for_each(|c| t.push_f(r.d(*c)));
    let sequence = |t: &mut EntityTable, a: i32, b: i32| {
        let mut n = 0;
        for v in r.iter().filter(|(c, _)| *c == a || *c == b).filter_map(|(_, v)| v.real()) {
            t.push_f(v);
            n += 1;
        }
        n
    };
    match kind {
        Kind::Line => doubles(t, &[10, 20, 30, 11, 21, 31]),
        Kind::LwPolyline => {
            t.push_i(r.int(70));
            t.push_f(r.d(38));
            for (c, v) in r.iter() {
                let Some(v) = v.real() else { continue };
                match c {
                    10 => t.push_fs(&[v, 0.0, 0.0]),
                    20 | 42 => {
                        let o = t.open_f();
                        let n = o.len();
                        if n > 1 {
                            o[if c == 20 { n - 2 } else { n - 1 }] = v;
                        }
                    }
                    _ => {}
                }
            }
        }
        Kind::Circle => doubles(t, &[10, 20, 30, 40]),
        Kind::Arc => doubles(t, &[10, 20, 30, 40, 50, 51]),
        Kind::Point => {
            doubles(t, &[10, 20]);
            t.push_f(if r.has(30) { r.d(30) } else { f64::NAN });
            // ad / kod: NCZ okuyucusunun eklediği alanlar
            for (c, own) in [1, 3].into_iter().zip(point) {
                t.push_str(r.name(c).or(Some(own)).filter(|s| !s.is_empty()).as_ref().map(std::slice::from_ref));
            }
        }
        Kind::Face3d | Kind::Solid | Kind::Trace => {
            doubles(t, &[10, 20, 30, 11, 21, 31, 12, 22, 32, 13, 23, 33]);
            t.push_i(r.int(70));
        }
        Kind::Text | Kind::Attrib | Kind::Attdef => {
            doubles(t, &[10, 20, 30]);
            t.push_fs(&[r.d_or(40, 1.0), r.d(50), r.d_or(41, 1.0), r.d(51), r.d(11), r.d(21)]);
            t.push_i(r.int(72));
            t.push_i(r.int(if kind == Kind::Attrib || kind == Kind::Attdef && r.has(74) { 74 } else { 73 }));
            t.push_i(r.has(11) as i32);
            t.push_i(style.0 as i32);
            t.push_i(r.int(if kind == Kind::Attdef && r.has(74) { 74 } else { 73 }));
            let flags = if kind == Kind::Text { r.int(extra::ATTRIB_FLAGS) } else { r.int(70) };
            if flags != 0 || kind == Kind::Attdef {
                t.push_i(flags);
            }
            t.push_str(Some(&[r.s(1).unwrap_or("")]));
            if kind == Kind::Attdef {
                t.push_str(Some(&[r.name(2).unwrap_or("")]));
                t.push_str(Some(&[r.s(3).unwrap_or("")]));
            }
        }
        Kind::MText => {
            doubles(t, &[10, 20, 30]);
            t.push_fs(&[r.d_or(40, 1.0), r.d(50), r.d(41), r.d_or(44, 1.0), r.d(11), r.d(21)]);
            t.push_i(r.int_or(71, 1));
            t.push_i(r.has(11) as i32);
            t.push_i(style.0 as i32);
            let mut parts: Vec<&str> = r.iter().filter(|(c, _)| *c == 3).map(|(_, v)| v.str()).collect();
            parts.extend(r.s(1));
            if parts.iter().any(|p| p.contains("^I")) {
                // sekmenin DXF'teki yazılışı; iki parçaya bölünmüş olabilir
                let tabbed = parts.concat().replace("^I", "\t");
                return t.push_str(Some(&[&tabbed]));
            }
            t.push_str(Some(&parts));
        }
        Kind::Insert => {
            doubles(t, &[10, 20, 30]);
            t.push_fs(&[41, 42, 43].map(|c| r.d_or(c, 1.0)));
            doubles(t, &[50, 44, 45]);
            t.push_i(r.int_or(70, 1));
            t.push_i(r.int_or(71, 1));
            t.push_str(r.name(2).as_ref().map(std::slice::from_ref));
        }
        Kind::Dimension => t.push_str(r.name(2).as_ref().map(std::slice::from_ref)),
        Kind::Ellipse => {
            doubles(t, &[10, 20, 30, 11, 21, 31]);
            t.push_fs(&[r.d_or(40, 1.0), r.d(41), r.d_or(42, 2.0 * std::f64::consts::PI)]);
        }
        Kind::Spline => {
            t.push_i(r.int(70));
            // DWG'den gelen kot, düğüm ve ağırlık ayrı kodludur
            let own = r.has(extra::DEGREE);
            let [cz, fz, knot, weight] = if own { [extra::CONTROL_Z, extra::FIT_Z, extra::KNOT, extra::WEIGHT] } else { [30, 31, 40, 41] };
            for (a, b) in [(10, 20), (11, 21), (cz, cz)] {
                let n = sequence(t, a, b);
                t.push_i(n);
            }
            sequence(t, fz, fz);
            t.push_i(if own { r.int(extra::DEGREE) } else { r.int(71) });
            let tail = sequence(t, knot, knot) + sequence(t, weight, weight);
            t.push_i(tail);
        }
        Kind::Leader => {
            sequence(t, 10, 20);
        }
        Kind::Ole2Frame => doubles(t, &[10, 20, 11, 21]),
        Kind::Hatch => {
            t.push_f(r.d(30));
        }
        Kind::Ray => {
            doubles(t, &[10, 20, 30, 11, 21, 31]);
            t.push_i((r.kind == "XLINE") as i32);
        }
        Kind::Other => t.push_str(Some(&[r.kind])),
        Kind::Polyline => unreachable!("VERTEX'lerle birlikte kapanır"),
    }
}

fn true_color_of(r: &Rec) -> Option<i32> {
    r.name(420)?.parse().ok()
}

/// Çizgi kalınlığı: PEGAXCAD genişletilmiş verisi ya da DXF 370.
fn lineweight(r: &Rec) -> Option<i32> {
    for k in 0..r.codes.len() {
        if r.codes[k] == 1001 && trim(r.vals[k].str()) == "PEGAXCAD" {
            for j in k + 1..r.codes.len() {
                match r.codes[j] {
                    1001 => break,
                    1070 => return r.vals[j].int(),
                    _ => {}
                }
            }
        }
    }
    r.has(370).then(|| r.int_or(370, -1))
}

fn xdictionary(r: &Rec) -> Option<String> {
    let k = r.iter().position(|(c, v)| c == 102 && trim(v.str()).eq_ignore_ascii_case("{ACAD_XDICTIONARY"))?;
    let j = (k + 1..r.codes.len()).find(|j| r.codes[*j] == 360)?;
    Some(trim(r.vals[j].str()).to_uppercase())
}

/// DXF 440: 0x02 ile başlıyorsa opaklık (0–255), 0x01 bloktan, 0 katmandan.
fn percent(v: i32) -> Option<i8> {
    match (v as u32) >> 24 {
        2 => Some(((255 - (v & 255)) as f64 / 2.55).round().clamp(0.0, 90.0) as i8),
        1 => Some(BY_BLOCK),
        _ => None,
    }
}
/// Uygulamanın genişletilmiş verisindeki son `code` değeri.
fn xdata<'a>(r: &Rec<'a>, app: &str, code: i32) -> Option<Val<'a>> {
    let k = r.iter().position(|(c, v)| c == 1001 && trim(v.str()).eq_ignore_ascii_case(app))?;
    r.iter().skip(k + 1).take_while(|g| g.0 != 1001).filter(|g| g.0 == code).last().map(|g| g.1)
}

/// 1001 PEGAXCAD … 1000 XCLIP, sonra 1010/1020 çiftleri (blok tanımı koordinatı).
fn clip_from_xdata(r: &Rec) -> Option<Vec<f64>> {
    let c = &r.codes;
    let k = r.iter().position(|(c, v)| c == 1001 && trim(v.str()) == "PEGAXCAD")?;
    let j = (k + 1..c.len()).find(|j| c[*j] == 1001 || (c[*j] == 1000 && trim(r.vals[*j].str()) == "XCLIP"))?;
    if c[j] != 1000 {
        return None;
    }
    let mut out = vec![];
    let mut j = j + 1;
    while j + 1 < c.len() && c[j] == 1010 && c[j + 1] == 1020 {
        out.extend([j, j + 1].map(|k| r.vals[k].real().unwrap_or(0.0)));
        j += 2;
    }
    (out.len() >= 6).then_some(out)
}

/// SPATIAL_FILTER sınırı, blok tanımı koordinatında. Sınır noktaları kırpma anındaki koordinattadır; "ters blok
/// dönüşümü" (12 değer, 3×4 satır sıralı) onları blok tanımına taşır. Böylece kırpılmış blok sonradan taşınsa /
/// kopyalansa da sınır blokla gider (AutoCAD gibi).
fn clip_polygon(r: &Rec) -> Option<Vec<f64>> {
    let (mut xs, mut ys, mut m) = (vec![], vec![], vec![]);
    let mut after73 = false; // 73'ten önceki 40: ön kırpma uzaklığı
    for (c, v) in r.iter() {
        let d = || match v {
            Val::Str(s) => parse_f64(trim(s)).unwrap_or(0.0),
            Val::Num(d) => d,
        };
        match c {
            10 => xs.push(d()),
            20 => ys.push(d()),
            73 => after73 = true,
            40 if after73 => m.push(d()),
            _ => {}
        }
    }
    let n = xs.len().min(ys.len());
    let mut p: Vec<f64> = match n {
        0 | 1 => return None,
        2 => {
            let (x0, x1) = (xs[0].min(xs[1]), xs[0].max(xs[1]));
            let (y0, y1) = (ys[0].min(ys[1]), ys[0].max(ys[1]));
            vec![x0, y0, x1, y0, x1, y1, x0, y1]
        }
        _ => (0..n).flat_map(|i| [xs[i], ys[i]]).collect(),
    };
    let mut apply = |a: &[f64]| {
        for q in p.chunks_exact_mut(2) {
            let (x, y) = (q[0], q[1]);
            q[0] = a[0] * x + a[1] * y + a[3];
            q[1] = a[4] * x + a[5] * y + a[7];
        }
    };
    let identity = |a: &[f64]| [(0, 1.0), (5, 1.0), (1, 0.0), (4, 0.0), (3, 0.0), (7, 0.0)].iter().all(|(i, v)| (a[*i] - v).abs() < 1e-12);
    if m.len() >= 24 && !identity(&m[12..24]) {
        apply(&m[12..24]); // sınır dönüşümü (genelde birim)
    }
    if m.len() >= 12 {
        apply(&m[..12]); // ters blok dönüşümü
    }
    Some(p)
}

/// Sırayla ilerleyen kod arayıcı. Kod yoksa imleç sona gider ve sonraki okumalar varsayılan döner.
struct Cursor<'r, 'a> {
    r: &'r Rec<'a>,
    k: usize,
}

impl Cursor<'_, '_> {
    fn seek(&mut self, code: i32) -> bool {
        while self.r.codes.get(self.k).is_some_and(|c| *c != code) {
            self.k += 1;
        }
        self.k < self.r.codes.len()
    }
    /// Bulunan değeri okur; imleç değerin üzerinde kalır.
    fn d(&mut self, code: i32) -> f64 {
        self.seek(code);
        self.r.vals.get(self.k).and_then(|v| v.real()).unwrap_or(0.0)
    }
    /// Tam sayıyı okur ve geçer; kod yoksa `None`.
    fn int(&mut self, code: i32, def: i32) -> Option<i32> {
        if !self.seek(code) {
            return None;
        }
        self.k += 1;
        Some(self.r.vals[self.k - 1].int().unwrap_or(def))
    }
}

fn parse_hatch(r: &Rec) -> Option<Hatch> {
    let gradient = r.int(450) == 1;
    let mut h = Hatch {
        solid: r.int(70) == 1 || gradient,
        grad_color: r.v(421).filter(|_| gradient).and_then(Val::int).map(true_color),
        name: r.name(2).unwrap_or("").to_owned(),
        angle: r.d(52),
        scale: r.d_or(41, 1.0),
        style: r.int(75),
        kind: r.int_or(76, 1),
        ..Default::default()
    };
    let mut c = Cursor { r, k: r.codes.iter().position(|c| *c == 91)? };
    let loops = r.vals[c.k].int()?;
    c.k += 1;
    for _ in 0..loops.min(MAX_LOOPS) {
        let Some(flags) = c.int(92, 0) else { break };
        let Some(n) = c.int(93, 0) else { break };
        let mut p: Vec<f64> = vec![];
        for _ in 0..n.min(MAX_LOOP_ITEMS) {
            if flags & 2 != 0 {
                // çoklu çizgi yolu
                for code in [10, 20] {
                    if !c.seek(code) {
                        break;
                    }
                    p.push(c.d(code));
                    c.k += 1;
                }
            } else {
                let Some(edge) = c.int(72, 1) else { break };
                match edge {
                    1 => {
                        let [x1, y1, x2, y2] = [10, 20, 11, 21].map(|k| c.d(k));
                        if p.is_empty() {
                            p.extend([x1, y1]);
                        }
                        p.extend([x2, y2]);
                    }
                    2 => {
                        let [cx, cy, rr, a1, a2] = [10, 20, 40, 50, 51].map(|k| c.d(k));
                        c.seek(73);
                        let ccw = r.vals.get(c.k).and_then(|v| v.int()).unwrap_or(1) != 0;
                        if ccw {
                            p.extend(arc_points(cx, cy, rr, a1, a2));
                        } else {
                            // saat yönü yay: noktaları ters sırayla
                            let q = arc_points(cx, cy, rr, -a2, -a1);
                            p.extend(q.chunks_exact(2).rev().flatten());
                        }
                    }
                    _ => {
                        let q = [10, 20].map(|k| c.d(k));
                        p.extend(q);
                    }
                }
            }
        }
        if p.len() >= 6 {
            h.loops.push(p);
            h.loop_flags.push(flags);
        }
    }
    if h.loops.is_empty() {
        return None;
    }
    // desen çizgileri: 78 adet; her biri 53 açı, 43/44 taban, 45/46 öteleme, 79 kesik sayısı, 49 kesikler
    if !h.solid {
        for _ in 0..c.int(78, 0).unwrap_or(0).min(64) {
            if !c.seek(53) {
                break;
            }
            let ang = c.d(53);
            c.k += 1;
            let mut l = vec![ang];
            l.extend([43, 44, 45, 46].map(|k| c.d(k)));
            let nd = c.int(79, 0).unwrap_or(0).clamp(0, 64) as usize;
            l.resize(5 + nd, 0.0);
            for v in &mut l[5..] {
                if !c.seek(49) {
                    break;
                }
                *v = c.d(49);
                c.k += 1;
            }
            h.lines.push(l);
        }
    }
    Some(h)
}
