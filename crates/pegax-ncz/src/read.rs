//! NCZ → DXF kayıtları. Şartname: `kaynak/kotlin/NczReader.kt`; kayıtlar hakeminkiyle grup grup aynıdır.
//!
//! Hakem, içeriği dosyanın sonunu aşan nesneyi yarıda bırakır (o ana dek yazılanlar kalır); burada `Option`/`?` aynı işi görür.

use crate::color::aci;
use pegax_dxf::Sink;
use pegax_geom::math::{hypot, to_degrees};
use pegax_model::text::trim;
use std::collections::HashSet;
use std::rc::Rc;

/// Hakemin sembol işareti: sembol kütüphanesi (.NCS) dosyada olmadığından her sembol bu blokla gösterilir.
pub const SYMBOL: &str = "PX_SEMBOL";
pub const AREA_LAYER: &str = "NCZ · Alan adları";
pub const LINETYPES: usize = 0xB28C;
pub const LINETYPE_SIZE: usize = 219;

#[derive(Clone, Copy)]
struct Rec {
    off: usize,
    len: usize,
    /// tür 15'te öznitelik bloğu dahil
    span: usize,
    prefix: u8,
}

struct Head {
    layer: Rc<str>,
    color: i32,
}

struct Layer {
    name: Rc<str>,
    color: i32,
    visible: bool,
}

pub struct Reader<'a, S> {
    b: &'a [u8],
    out: &'a mut S,
    layers: Rc<[Layer]>,
    /// basit kesik desenler: çizgi, boşluk, …
    dashes: Vec<Option<Vec<f32>>>,
    label_height: f64,
    unread: usize,
    /// içeriği dosyanın sonunu aşan nesne
    damaged: usize,
}

impl<'a, S: Sink> Reader<'a, S> {
    pub fn new(b: &'a [u8], out: &'a mut S) -> Self {
        let mut r = Reader { b, out, layers: Rc::new([]), dashes: vec![], label_height: 0.6, unread: 0, damaged: 0 };
        r.layers = r.layer_table().into();
        r.dashes = r.linetypes();
        let d = |k: usize| r.d(0x31 + k).unwrap_or(0.0);
        let ext = (d(16) - d(0)).abs().max((d(24) - d(8)).abs());
        r.label_height = if ext.is_finite() && ext > 0.0 { ext / 700.0 } else { 0.6 }.clamp(0.2, 3.0);
        r
    }

    /// Dönüş: türü okunmadığı için atlanan ve bozuk nesne sayısı.
    pub fn run(mut self) -> (usize, usize) {
        self.s(0, "SECTION");
        self.s(2, "TABLES");
        self.s(0, "TABLE");
        self.s(2, "LAYER");
        let mut seen = HashSet::new();
        for l in Rc::clone(&self.layers).iter() {
            if seen.insert(l.name.to_uppercase()) {
                self.s(0, "LAYER");
                self.s(2, if l.name.is_empty() { "0" } else { &l.name });
                self.i(70, 0);
                let c = aci(l.color, true);
                self.i(62, if l.visible { c } else { -c });
            }
        }
        self.s(0, "LAYER");
        self.s(2, AREA_LAYER);
        self.i(70, 0);
        self.i(62, 2);
        for (c, v) in [(0, "ENDTAB"), (0, "ENDSEC"), (0, "SECTION"), (2, "BLOCKS")] {
            self.s(c, v);
        }
        self.symbol_block();
        for (name, recs) in self.block_defs() {
            self.s(0, "BLOCK");
            self.s(2, &name);
            self.ds(&[(10, 0.0), (20, 0.0)]);
            recs.into_iter().for_each(|r| self.emit(r));
            self.s(0, "ENDBLK");
        }
        for (c, v) in [(0, "ENDSEC"), (0, "SECTION"), (2, "ENTITIES")] {
            self.s(c, v);
        }
        self.chain();
        self.s(0, "ENDSEC");
        self.s(0, "EOF");
        (self.unread, self.damaged)
    }

    // ------------------------------------------------------------------ ham okuma

    fn bytes<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.b.get(at..at.checked_add(N)?)?.try_into().ok()
    }
    fn byte(&self, at: usize) -> Option<u8> {
        self.b.get(at).copied()
    }
    fn int(&self, at: usize) -> Option<i32> {
        self.bytes(at).map(i32::from_le_bytes)
    }
    fn d(&self, at: usize) -> Option<f64> {
        self.bytes(at).map(f64::from_le_bytes)
    }
    fn f32(&self, at: usize) -> Option<f32> {
        self.bytes(at).map(f32::from_le_bytes)
    }
    fn f(&self, at: usize) -> Option<f64> {
        self.f32(at).map(f64::from)
    }
    /// Kot: tanımsız alanlarda kalan çok küçük ya da anlamsız değerler 0 sayılır.
    fn z(&self, at: usize) -> Option<f64> {
        self.f(at).map(elevation)
    }
    /// Uzunluğu ilk baytında olan yazı.
    fn str(&self, at: usize) -> Option<String> {
        let n = self.byte(at)? as usize;
        Some(decode(&self.b[at + 1..(at + 1 + n).min(self.b.len())]))
    }

    // ------------------------------------------------------------------ çıkış

    fn s(&mut self, code: i32, v: &str) {
        if v.contains(['\r', '\n']) {
            self.out.g(code, &v.replace(['\r', '\n'], " "));
        } else {
            self.out.g(code, v);
        }
    }
    fn i(&mut self, code: i32, v: i32) {
        self.out.gi(code, v);
    }
    fn ds(&mut self, v: &[(i32, f64)]) {
        v.iter().for_each(|(c, v)| self.out.gd(*c, *v));
    }

    // ------------------------------------------------------------------ yapı

    fn rec_at(&self, i: usize) -> Option<Rec> {
        if i + 6 > self.b.len() {
            return None;
        }
        let prefix = self.b[i];
        let n = self.int(i + 1)?;
        if !(20..=50_000_000).contains(&n) || i + 5 + n as usize > self.b.len() {
            return None;
        }
        let n = n as usize;
        let r = Rec { off: i + 5, len: n, span: n, prefix };
        let kind = match prefix {
            0x1E | 0x1B | 0x1D => return Some(r),
            0x15 | 0x16 => self.b[i + 6],
            // kod tablosu
            0x21 => self.b[i + 5],
            _ => return None,
        };
        if ![1, 2, 3, 4, 5, 6, 7, 9, 10, 12, 13, 14, 15, 28, 37].contains(&kind) {
            return None;
        }
        if kind == 15 && self.int(r.off + 105) == Some(-2) {
            // öznitelik bloğu kaydın boyuna dahil değildir
            if let Some(l) = self.int(r.off + 109).filter(|l| *l > 0 && r.off + 105 + *l as usize <= self.b.len()) {
                return Some(Rec { span: 105 + l as usize, ..r });
            }
        }
        Some(r)
    }

    fn chain(&mut self) {
        let good_run = |r: &Self, start: usize| {
            let mut i = start;
            for _ in 0..3 {
                match r.rec_at(i) {
                    Some(x) => i = x.off + x.span,
                    None => return i == r.b.len(),
                }
            }
            true
        };
        let mut i = self.int(0x2D).map_or(0, |v| v as i64 + 5);
        if i < 0x30 || i >= self.b.len() as i64 {
            i = 0x30;
        }
        let mut i = i as usize;
        while i < self.b.len() {
            if let Some(r) = self.rec_at(i) {
                self.emit(r);
                i = r.off + r.span;
                continue;
            }
            // tanınmayan yapı: ardışık üç geçerli kaydın başladığı ilk yerden sürer
            self.unread += self.unknown_objects(i);
            i += 1;
            while i < self.b.len() && !(self.rec_at(i).is_some() && good_run(self, i)) {
                i += 1;
            }
        }
    }

    /// Atlanacak yerdeki düzgün boylu ama türü tanınmayan çizim kayıtları (hakem saymaz; kayıtta kaybolacakları bildirilir).
    fn unknown_objects(&self, mut i: usize) -> usize {
        let mut n = 0;
        while let (Some(0x15 | 0x16), Some(len)) = (self.byte(i), self.int(i.saturating_add(1)).filter(|n| *n >= 20)) {
            if i + 5 + len as usize > self.b.len() || self.rec_at(i).is_some() {
                break;
            }
            n += 1;
            i += 5 + len as usize;
        }
        n
    }

    /// Blok tanımları: 0x0F blok başı (ad), 0x15/0x16 nesneler, 0x10 blok sonu. Eski sürümlerde bölüm yoktur.
    fn block_defs(&self) -> Vec<(String, Vec<Rec>)> {
        let mut out = vec![];
        let Some(i) = self.int(0x29).map(|v| v as i64 + 5).filter(|i| *i >= 0x30 && *i + 6 <= self.b.len() as i64) else { return out };
        let mut i = i as usize;
        if self.b[i] != 0x0F {
            return out;
        }
        let mut open: Option<(String, Vec<Rec>)> = None;
        while let (Some(prefix), Some(n)) = (self.byte(i), self.int(i + 1)) {
            if n < 0 || i + 5 + n as usize > self.b.len() {
                break;
            }
            match (prefix, &mut open) {
                (0x0F, _) => open = Some((trim(&self.str(i + 5).unwrap_or_default()).to_owned(), vec![])),
                (0x10, _) if n == 0 => out.extend(open.take().filter(|b| !b.0.is_empty())),
                (0x15 | 0x16, Some(b)) => b.1.extend(self.rec_at(i)),
                _ => break,
            }
            i += 5 + n as usize;
        }
        out
    }

    /// Katman tablosu (başlık 0x0D): 29 baytlık kayıtlar; görünürlük, uzunluk + 20 baytlık ad, renk no.
    fn layer_table(&self) -> Vec<Layer> {
        let mut out = vec![];
        let Some(at) = self.int(0x0D).filter(|v| *v > 0 && *v as usize + 22 <= self.b.len()).map(|v| v as usize) else { return out };
        let count = ((self.int(at + 1).unwrap_or(0).saturating_sub(13)) / 29).clamp(0, 4096) as usize;
        for q in (0..count).map(|k| at + 22 + 29 * k).take_while(|q| q + 23 <= self.b.len()) {
            out.push(Layer {
                name: decode(&self.b[q + 1..q + 1 + (self.b[q] as usize).min(20)]).into(),
                color: u16::from_le_bytes([self.b[q + 21], self.b[q + 22]]) as i32,
                visible: self.b[q - 4] & 1 == 1,
            });
        }
        out
    }

    /// Çizgi tipleri: yalnız basit kesik desenler; sembollü (büyük artı değerli) tipler düz çizilir.
    fn linetypes(&self) -> Vec<Option<Vec<f32>>> {
        let end = self.int(0x0D).map(|v| v as usize).filter(|v| *v > LINETYPES && *v <= self.b.len()).unwrap_or(self.b.len());
        let mut out = vec![];
        let mut q = LINETYPES;
        while q + LINETYPE_SIZE <= end && out.len() < 2000 && (1..=10).contains(&self.b[q]) {
            let mut pattern = vec![];
            let count = self.b[q + 11] as usize;
            let simple = (2..=8).contains(&count)
                && (1..count).all(|e| {
                    let at = |k: usize| self.f32(q + k + 10 * e).unwrap_or(0.0);
                    let (dash, gap) = (at(12), at(16));
                    if dash == 0.0 && gap == 0.0 {
                        return true;
                    }
                    if dash <= 0.0 || dash > 1000.0 || !(-1000.0..=0.0).contains(&gap) {
                        return false;
                    }
                    pattern.extend([dash, -gap]);
                    true
                });
            let total = pattern.iter().fold(0f32, |s, v| s + v);
            out.push(Some(pattern).filter(|p| simple && p.len() >= 2 && total > 1e-3));
            q += LINETYPE_SIZE;
        }
        out
    }

    // ------------------------------------------------------------------ nesneler

    /// Eşkenar dörtgen + merkez noktası; renk ve ölçek yerleşimden gelir.
    fn symbol_block(&mut self) {
        self.s(0, "BLOCK");
        self.s(2, SYMBOL);
        self.ds(&[(10, 0.0), (20, 0.0)]);
        self.s(0, "LWPOLYLINE");
        self.s(8, "0");
        self.i(62, 0);
        self.i(70, 1);
        for (x, y) in [(0.0, 0.7), (0.7, 0.0), (0.0, -0.7), (-0.7, 0.0)] {
            self.ds(&[(10, x), (20, y)]);
        }
        self.s(0, "CIRCLE");
        self.s(8, "0");
        self.i(62, 0);
        self.ds(&[(10, 0.0), (20, 0.0), (40, 0.12)]);
        self.s(0, "ENDBLK");
    }

    fn head(&mut self, h: &Head, kind: &str) {
        self.s(0, kind);
        self.s(8, &h.layer);
        if h.color != 0 {
            self.i(62, aci(h.color, false));
        }
    }
    fn line(&mut self, h: &Head, p: [f64; 3], q: [f64; 3]) {
        self.head(h, "LINE");
        self.ds(&[(10, p[0]), (20, p[1]), (30, p[2]), (11, q[0]), (21, q[1]), (31, q[2])]);
    }

    fn emit(&mut self, r: Rec) {
        if r.prefix == 0x15 || r.prefix == 0x16 {
            self.damaged += self.entity(r).is_none() as usize;
        }
    }

    fn entity(&mut self, r: Rec) -> Option<()> {
        let o = r.off;
        // 0x16: ortak başlıktan sonra 28 baytlık ek alan (@… öznitelik anahtarı)
        let x = if r.prefix == 0x16 { 28 } else { 0 };
        let a = o + 81 + x;
        let layer_no = self.byte(o + 2)? as usize;
        let color = self.byte(o + 32)? as i32;
        let dash = self.dashes.get(self.byte(o + 27)? as usize).cloned().flatten();
        let layer = match self.layers.get(layer_no) {
            Some(l) if l.name.is_empty() => "0".into(),
            Some(l) => l.name.clone(),
            None => layer_no.to_string().into(),
        };
        let head = Head { layer, color };
        let (north, east) = (self.d(o + 3)?, self.d(o + 11)?);
        let z0 = self.z(o + 19)?;
        let point = [(10, east), (20, north), (30, z0)];
        match self.byte(o + 1)? {
            1 => {
                let (name, code) = (self.str(a)?, self.str(a + 11)?);
                self.head(&head, "POINT");
                self.ds(&[(10, east), (20, north), (30, self.f(o + 19)?)]);
                for (c, v) in [(1, trim(&name)), (3, trim(&code))] {
                    if !v.is_empty() {
                        self.s(c, v);
                    }
                }
            }
            2 => {
                let (e2, n2, z2) = (self.d(a + 8)?, self.d(a)?, self.z(a + 16)?);
                let ends = [[east, north, z0], [e2, n2, z2]];
                match dash {
                    None => self.line(&head, ends[0], ends[1]),
                    Some(p) => Dasher::new(&p).run(ends[0], ends[1], &mut |p, q| self.line(&head, p, q)),
                }
            }
            3 => {
                self.head(&head, "CIRCLE");
                self.ds(&point);
                self.ds(&[(40, self.d(a)?)]);
            }
            4 => {
                self.head(&head, "ARC");
                self.ds(&point);
                for (c, at) in [(40, 0), (50, 18), (51, 26)] {
                    let v = self.d(a + at)?;
                    self.ds(&[(c, if c == 40 { v } else { to_degrees(v) })]);
                }
            }
            5 => {
                self.head(&head, "TEXT");
                self.ds(&point);
                self.ds(&[(40, self.f(a)?)]);
                self.ds(&[(50, to_degrees(self.f(a + 4)?))]);
                let t = self.str(a + 11)?;
                self.s(1, &t);
            }
            6 => {
                self.head(&head, "INSERT");
                self.s(2, SYMBOL);
                self.ds(&point[..2]);
                let s = self.f(a).map(|s| if s > 0.0 && s < 1000.0 { s } else { 1.0 })?;
                self.ds(&[(41, s), (42, s)]);
                self.ds(&[(50, to_degrees(self.f(a + 4)?))]);
            }
            7 => self.polyline(r, a, dash.as_deref(), &head)?,
            9 => {
                // eşyükselti eğrisi: @126'dan 9 baytlık köşeler; bayrak 0 = asıl köşe, 1 = yumuşatma kontrol noktası
                let first = 126 + x;
                if r.len > first + 9 {
                    self.head(&head, "LWPOLYLINE");
                    self.i(70, 0);
                    if z0 != 0.0 {
                        self.ds(&[(38, z0)]);
                    }
                    self.ds(&point[..2]);
                    for q in (first..=r.len - 9).step_by(9).map(|q| o + q) {
                        if self.byte(q + 8)? == 0 {
                            self.ds(&[(10, east + self.f(q + 4)?)]);
                            self.ds(&[(20, north + self.f(q)?)]);
                        }
                    }
                }
            }
            10 => {
                let (n2, e2) = (self.d(a + 18)?, self.d(a + 26)?);
                if n2.is_finite() && e2.is_finite() {
                    self.head(&head, "LWPOLYLINE");
                    self.i(70, 1);
                    if z0 != 0.0 {
                        self.ds(&[(38, z0)]);
                    }
                    for (e, n) in [(east, north), (e2, north), (e2, n2), (east, n2)] {
                        self.ds(&[(10, e), (20, n)]);
                    }
                }
            }
            12 => {
                // üçgen kaydında ek alan kayması yoktur
                self.head(&head, "3DFACE");
                self.ds(&[(10, east), (20, north), (30, self.f(o + 19)?)]);
                for (c, at) in [(1, 81), (2, 101), (3, 101)] {
                    self.ds(&[(10 + c, self.d(o + at + 8)?)]);
                    self.ds(&[(20 + c, self.d(o + at)?)]);
                    self.ds(&[(30 + c, self.f(o + at + 16)?)]);
                }
            }
            13 => {
                let name = self.str(a)?;
                let name = trim(&name);
                if !name.is_empty() {
                    self.head(&head, "INSERT");
                    self.s(2, name);
                    self.ds(&point[..2]);
                    let valid = |v: &f64| v.is_finite() && *v != 0.0 && v.abs() < 1e4;
                    let sx = Some(self.d(a + 51)?).filter(valid).unwrap_or(1.0);
                    let sy = Some(self.d(a + 59)?).filter(valid).unwrap_or(sx);
                    self.ds(&[(41, sx), (42, sy)]);
                    let rot = self.d(a + 43)?;
                    if rot.is_finite() && rot != 0.0 && rot.abs() < 100.0 {
                        self.ds(&[(50, to_degrees(rot))]);
                    }
                }
            }
            14 => {}
            _ => self.unread += 1,
        }
        Some(())
    }

    /// Çoklu çizgi, kapalı alan ve dolgulu alan; köşe (K, D, kot) üç double.
    fn polyline(&mut self, r: Rec, a: usize, dash: Option<&[f32]>, head: &Head) -> Option<()> {
        let v0 = a + 27;
        let nv = (r.off + r.len).saturating_sub(v0) / 24;
        if nv < 2 {
            return Some(());
        }
        let flags = self.byte(a + 15)?;
        let (closed, filled) = (flags & 1 != 0, flags & 2 != 0);
        let v = (0..nv).map(|k| Some([self.d(v0 + 24 * k + 8)?, self.d(v0 + 24 * k)?, elevation(self.d(v0 + 24 * k + 16)?)]));
        let v: Vec<[f64; 3]> = v.collect::<Option<_>>()?;
        let z = v[0][2];
        let plan = |r: &mut Self| v.iter().for_each(|p| r.ds(&[(10, p[0]), (20, p[1])]));
        if filled && nv >= 3 {
            self.head(head, "HATCH");
            if z != 0.0 {
                self.ds(&[(30, z)]);
            }
            for (c, n) in [(70, 1), (91, 1), (92, 2), (72, 0), (73, 1), (93, nv as i32)] {
                self.i(c, n);
            }
            plan(self);
        }
        let name = self.str(a)?;
        let name = trim(&name);
        if (closed || filled) && !name.is_empty() && nv >= 3 {
            // alan adı ağırlık merkezinde
            let (mut a2, mut cx, mut cy) = (0.0, 0.0, 0.0);
            for (k, p) in v.iter().enumerate() {
                let q = v[(k + 1) % nv];
                let cr = p[0] * q[1] - q[0] * p[1];
                a2 += cr;
                cx += (p[0] + q[0]) * cr;
                cy += (p[1] + q[1]) * cr;
            }
            if f64::abs(a2) > 1e-9 {
                let (px, py) = (cx / (3.0 * a2), cy / (3.0 * a2));
                self.s(0, "TEXT");
                self.s(8, AREA_LAYER);
                self.ds(&[(10, px), (20, py), (40, self.label_height * 1.4)]);
                self.i(72, 1);
                self.i(73, 2);
                self.ds(&[(11, px), (21, py)]);
                self.s(1, name);
            }
        }
        if let Some(p) = dash {
            let mut d = Dasher::new(p);
            v.windows(2).for_each(|w| d.run(w[0], w[1], &mut |p, q| self.line(head, p, q)));
        } else if v.iter().all(|p| p[2] == z) {
            self.head(head, "LWPOLYLINE");
            self.i(70, closed as i32);
            if z != 0.0 {
                self.ds(&[(38, z)]);
            }
            plan(self);
        } else {
            self.head(head, "POLYLINE");
            self.i(66, 1);
            self.i(70, 8 | closed as i32);
            self.ds(&[(10, 0.0), (20, 0.0), (30, 0.0)]);
            for p in &v {
                self.s(0, "VERTEX");
                self.s(8, &head.layer);
                self.ds(&[(10, p[0]), (20, p[1]), (30, p[2])]);
                self.i(70, 32);
            }
            self.s(0, "SEQEND");
        }
        Some(())
    }
}

pub fn elevation(v: f64) -> f64 {
    if v.is_finite() && v.abs() >= 1e-3 && v.abs() < 1e5 {
        v
    } else {
        0.0
    }
}

/// CP1254; tanımsız baytlar Java'daki gibi U+FFFD.
fn decode(b: &[u8]) -> String {
    let (s, _) = encoding_rs::WINDOWS_1254.decode_without_bom_handling(b);
    if s.contains(|c| ('\u{80}'..='\u{9f}').contains(&c)) {
        s.chars().map(|c| if ('\u{80}'..='\u{9f}').contains(&c) { '\u{FFFD}' } else { c }).collect()
    } else {
        s.into_owned()
    }
}

/// Kesik desen; köşelerden kesilmeden geçer.
struct Dasher<'p> {
    pattern: &'p [f32],
    k: usize,
    left: f32,
}

impl<'p> Dasher<'p> {
    fn new(pattern: &'p [f32]) -> Self {
        Dasher { pattern, k: 0, left: pattern[0] }
    }
    fn run(&mut self, p: [f64; 3], q: [f64; 3], emit: &mut impl FnMut([f64; 3], [f64; 3])) {
        let len = hypot(q[0] - p[0], q[1] - p[1]);
        if len.is_nan() || len <= 0.0 {
            return;
        }
        let run = len.max(1e-12);
        let at = |s: f64| {
            let (x, y) = (p[0] + (q[0] - p[0]) * s, p[1] + (q[1] - p[1]) * s);
            [x, y, p[2] + (q[2] - p[2]) * (hypot(x - p[0], y - p[1]) / run)]
        };
        let (mut t, mut guard) = (0.0, 0);
        while t < len && guard < 200_000 {
            guard += 1;
            let step = (self.left as f64).min(len - t);
            if self.k % 2 == 0 {
                emit(at(t / len), at((t + step) / len));
            }
            t += step;
            self.left -= step as f32;
            if self.left <= 1e-6 {
                self.k = (self.k + 1) % self.pattern.len();
                self.left = self.pattern[self.k];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_and_absurd_elevations_are_zero() {
        assert_eq!([1e-4, 2e5, -2e5, 812.5, -3.0].map(elevation), [0.0, 0.0, 0.0, 812.5, -3.0]);
        assert_eq!(elevation(f64::NAN), 0.0);
    }

    /// JVM'in CP1254 çözümü: tanımsız bayt U+FFFD.
    #[test]
    fn decodes_like_the_jvm() {
        assert_eq!(decode(b"\xDD\xDE\xD0\x80\x81\x9F"), "İŞĞ€\u{FFFD}Ÿ");
    }

    /// Hakemden ayrılık: yazıdaki satır sonu hakemin DXF çıktısını bozar, burada boşluk olur.
    #[test]
    fn line_breaks_become_spaces() {
        #[derive(Default)]
        struct Got(Vec<String>);
        impl Sink for Got {
            fn g(&mut self, _: i32, v: &str) {
                self.0.push(v.to_owned());
            }
            fn gd(&mut self, _: i32, _: f64) {}
        }
        let mut out = Got::default();
        Reader::new(&[0; 200], &mut out).s(1, "a\r\nb");
        assert_eq!(out.0, ["a  b"]);
    }
}
