//! DWG nesnelerinden DXF kayıtları. Kayıt ve grup sırası hakemle (`DwgReader.toDxf`) aynıdır.
//!
//! Önce bütün nesnelerin yalnız yeri ve sahibi okunur ([`Entry`], 32 bayt); içerik yazılırken bir kez daha okunup hemen
//! bırakılır. Büyük çizimde nesneler iki kez (burada ve belgede) bellekte durmaz.

use crate::file::File;
use crate::object::{BlockHeader, Common, Dict, Ent, HatchData, LType, Layer, Object, Record, SpatialFilter, Style, Type, Xdata, V};
use pegax_dxf::{extra, Sink};
use pegax_geom::math::to_degrees;
use std::collections::HashMap;
use std::rc::Rc;

struct Entry {
    handle: u64,
    owner: u64,
    offset: i64,
    mode: u8,
    kind: Type,
}

/// Tutamaçla erişilen, ekleme sırasını koruyan tablo.
struct Table<T> {
    items: Vec<(u64, T)>,
    at: HashMap<u64, usize>,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Table { items: vec![], at: HashMap::new() }
    }
}

impl<T> Table<T> {
    fn insert(&mut self, h: u64, v: T) {
        match self.at.get(&h) {
            Some(&k) => self.items[k].1 = v,
            None => {
                self.at.insert(h, self.items.len());
                self.items.push((h, v));
            }
        }
    }
    fn get(&self, h: u64) -> Option<&T> {
        self.at.get(&h).map(|k| &self.items[*k].1)
    }
    /// Hakemin `HashMap<Long, …>` dolaşma sırası. Katman ve blok sırası (dolayısıyla çizim sırası) buna bağlıdır.
    fn java_order(&self) -> Vec<&(u64, T)> {
        let mut cap = 16;
        while self.items.len() > cap / 4 * 3 {
            cap *= 2;
        }
        let bucket = |h: u64| {
            let h = (h ^ h >> 32) as u32;
            (h ^ h >> 16) as usize & (cap - 1)
        };
        let mut v: Vec<_> = self.items.iter().collect();
        v.sort_by_key(|(h, _)| bucket(*h));
        v
    }
}

#[derive(Default)]
struct Tables {
    layers: Table<Layer>,
    styles: Table<Style>,
    ltypes: Table<LType>,
    blocks: Table<BlockHeader>,
    dicts: HashMap<u64, Dict>,
    apps: HashMap<u64, String>,
    filters: HashMap<u64, SpatialFilter>,
    /// BLOCK_HEADER → BLOCK varlığındaki ad
    block_names: HashMap<u64, String>,
}

impl Tables {
    fn add(&mut self, h: u64, r: Record) {
        match r {
            Record::Layer(l) => self.layers.insert(h, l),
            Record::Style(s) if !s.name.is_empty() => self.styles.insert(h, s),
            Record::LType(l) if !["", "ByLayer", "ByBlock", "Continuous"].iter().any(|n| l.name.eq_ignore_ascii_case(n)) => {
                self.ltypes.insert(h, l)
            }
            Record::Style(_) | Record::LType(_) => {}
            Record::Block(b) => self.blocks.insert(h, b),
            Record::App(n) => drop(self.apps.insert(h, n)),
            Record::Dict(d) => drop(self.dicts.insert(h, d)),
            Record::Filter(f) => drop(self.filters.insert(h, f)),
        }
    }

    fn layer_name(&self, h: u64) -> &str {
        self.layers.get(h).map(|l| l.name.as_str()).filter(|n| !n.is_empty()).unwrap_or("0")
    }

    /// Adsız bloklar (*D, *T, *U…) dosyada numarasız saklanır; tutamaçla benzersiz ad verilir.
    fn block_name(&self, h: u64) -> String {
        let unnamed = || format!("BLK_{h}");
        let Some(b) = self.blocks.get(h) else { return unnamed() };
        let n = if b.name.is_empty() { self.block_names.get(&h).cloned().unwrap_or_else(unnamed) } else { b.name.clone() };
        if b.anonymous || n.starts_with('*') && n.encode_utf16().count() <= 2 {
            format!("{n}_{h}")
        } else {
            n
        }
    }

    /// Blok kaydının uzantı sözlüğünde dinamik blok tanımı var.
    fn is_dynamic(&self, h: u64) -> bool {
        self.blocks.get(h).and_then(|b| self.dicts.get(&b.xdic)).is_some_and(|d| d.find("ACAD_ENHANCEDBLOCK").is_some())
    }

    /// `app` uygulamasının genişletilmiş verisi.
    fn xdata<'x>(&'x self, list: &'x [(u64, Xdata)], app: &'x str) -> impl Iterator<Item = &'x Xdata> {
        list.iter().filter(move |x| self.apps.get(&x.0).is_some_and(|n| n.eq_ignore_ascii_case(app))).map(|x| &x.1)
    }

    /// INSERT'in XCLIP sınırı: uzantı sözlüğü → ACAD_FILTER → SPATIAL.
    fn clip_of(&self, xdic: u64) -> Option<u64> {
        let f = self.dicts.get(&self.dicts.get(&xdic)?.find("ACAD_FILTER")?)?;
        f.find("SPATIAL").filter(|h| self.filters.contains_key(h))
    }
}

/// Varlık dizini.
#[derive(Default)]
struct Index {
    entries: Vec<Entry>,
    /// tutamaçlar artan sırada
    sorted: bool,
    /// (sahip, dizin sırası), sahibe göre sıralı
    children: Vec<(u64, u32)>,
    /// uzantı sözlüğü olan INSERT'ler: (dizin sırası, sözlük)
    with_dict: Vec<(usize, u64)>,
    /// türü okunmayan varlık sayısı (kâğıt alanı dışında)
    unread: usize,
    /// okunamayan nesne sayısı
    damaged: usize,
}

struct Writer<'a, S> {
    f: &'a File<'a>,
    t: Tables,
    ix: Index,
    used_filters: Vec<u64>,
    /// model alanından ortalama her kaçıncı varlık yazılır
    step: usize,
    out: &'a mut S,
}

/// Dönüş: türü okunmadığı için atlanan varlık ve bozuk nesne sayısı.
pub fn write<S: Sink>(f: &File, out: &mut S) -> (usize, usize) {
    let (t, ix) = index(f, out.full());
    let mut w = Writer { f, t, ix, used_filters: vec![], step: 1, out };
    w.all();
    (w.ix.unread, w.ix.damaged)
}

/// Model alanından yaklaşık `most` varlık, dağınık; varlık sayısı bunun dört katını aşmıyorsa yazılmaz.
pub fn write_some<S: Sink>(f: &File, out: &mut S, most: usize) -> bool {
    if f.objects.len() <= 4 * most {
        return false;
    }
    let (t, ix) = index(f, out.full());
    let n = ix.entries.iter().filter(|e| e.mode == 2).count();
    let mut w = Writer { f, t, ix, used_filters: vec![], step: n.div_ceil(most).max(1), out };
    w.all();
    true
}

/// Dizinleme sırasında bir nesneden çıkan.
enum Found {
    Damaged,
    Unread,
    Record(u64, Box<Record>),
    /// BLOCK_HEADER, BLOCK varlığındaki ad
    BlockName(u64, String),
    /// varlık, INSERT'in uzantı sözlüğü (yoksa 0)
    Entry(Entry, u64),
}
fn found(f: &File, offset: i64, full: bool) -> Option<Found> {
    let Some(b) = f.object(offset) else { return Some(Found::Damaged) };
    let mut o = match Object::open(f, &b) {
        Ok(Some(o)) => o,
        Ok(None) => return None,
        Err(_) => return Some(Found::Damaged),
    };
    match o.record() {
        Ok(Some((h, r))) => return Some(Found::Record(h, Box::new(r))),
        Ok(None) => {}
        Err(_) => return Some(Found::Damaged),
    }
    let unread = |mut o: Object| o.entity_common().is_ok_and(|c| c.mode != 1).then_some(Found::Unread);
    match o.kind {
        Type::End => None,
        Type::Attdef if !full => None,
        Type::Ray | Type::XLine if !full => unread(o),
        Type::Unread => unread(o),
        Type::Block => o.entity().ok().filter(|e| !e.name.is_empty()).map(|e| Found::BlockName(e.c.owner, e.name)),
        kind => {
            let Ok(c) = o.entity_common() else { return Some(Found::Damaged) };
            let xdic = if matches!(kind, Type::Insert | Type::MInsert) { c.xdic } else { 0 };
            Some(Found::Entry(Entry { handle: c.handle, owner: c.owner, offset, mode: c.mode, kind }, xdic))
        }
    }
}

/// Tablo kayıtları bütün, varlıklar yalnız yer ve sahibiyle. Bozuk nesne atlanır. Nesneler çekirdeklere bölünür, sonuç dosya
/// sırasıyla birleşir.
fn index(f: &File, full: bool) -> (Tables, Index) {
    /// bundan az nesne için iş parçacığı açılmaz
    const LEAST: usize = 20_000;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(f.objects.len() / LEAST + 1);
    let take = |part: &[(u64, i64)]| part.iter().filter_map(|o| found(f, o.1, full)).collect::<Vec<_>>();
    let parts = std::thread::scope(|s| {
        let mut parts = f.objects.chunks(f.objects.len().div_ceil(threads).max(1));
        let first = parts.next().unwrap_or_default();
        let rest: Vec<_> = parts.map(|p| s.spawn(move || take(p))).collect();
        let mut all = vec![take(first)];
        all.extend(rest.into_iter().map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))));
        all
    });
    let mut t = Tables::default();
    let mut entries = Table::default();
    let mut dicts = HashMap::new();
    let (mut unread, mut damaged) = (0, 0);
    for o in parts.into_iter().flatten() {
        match o {
            Found::Damaged => damaged += 1,
            Found::Unread => unread += 1,
            Found::Record(h, r) => t.add(h, *r),
            Found::BlockName(h, name) => drop(t.block_names.insert(h, name)),
            Found::Entry(e, xdic) => {
                if xdic != 0 {
                    dicts.insert(e.handle, xdic);
                }
                // tutamaç yinelenirse yeri ilkininki, içeriği sonuncununki
                entries.insert(e.handle, e);
            }
        }
    }
    let entries: Vec<Entry> = entries.items.into_iter().map(|(_, e)| e).collect();
    let mut children: Vec<_> = entries.iter().enumerate().filter(|(_, e)| e.mode == 0).map(|(i, e)| (e.owner, i as u32)).collect();
    children.sort_unstable();
    let with_dict = entries.iter().enumerate().filter_map(|(i, e)| Some((i, *dicts.get(&e.handle)?))).collect();
    (t, Index { sorted: entries.is_sorted_by_key(|e| e.handle), entries, children, with_dict, unread, damaged })
}

fn hex(h: u64) -> String {
    format!("{h:X}")
}

impl<S: Sink> Writer<'_, S> {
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
    fn d(&mut self, code: i32, v: f64) {
        self.out.gd(code, v);
    }
    fn ds(&mut self, v: &[(i32, f64)]) {
        v.iter().for_each(|(c, v)| self.out.gd(*c, *v));
    }
    fn section(&mut self, name: &str) {
        self.out.g(0, "SECTION");
        self.out.g(2, name);
    }
    fn table(&mut self, name: &str) {
        self.out.g(0, "TABLE");
        self.out.g(2, name);
    }

    fn all(&mut self) {
        self.header();
        self.tables();
        self.blocks();
        self.model();
        self.clips();
        self.out.g(0, "EOF");
    }

    fn header(&mut self) {
        self.section("HEADER");
        self.s(9, "$LTSCALE");
        self.d(40, self.f.ltscale);
        self.s(9, "$PLINEGEN");
        self.i(70, self.f.plinegen as i32);
        self.s(0, "ENDSEC");
    }

    fn tables(&mut self) {
        let t = std::mem::take(&mut self.t);
        self.section("TABLES");
        if !t.ltypes.items.is_empty() {
            self.table("LTYPE");
            for (_, l) in &t.ltypes.items {
                self.s(0, "LTYPE");
                self.s(2, &l.name);
                self.i(70, 0);
                self.s(3, &l.desc);
                self.i(72, 65);
                self.i(73, l.dashes.len() as i32);
                self.d(40, l.total);
                for d in &l.dashes {
                    let f = d.flags & 7;
                    self.d(49, d.len);
                    self.i(74, f);
                    if f != 0 {
                        self.i(75, d.shape);
                        self.ds(&[(46, d.scale), (50, d.rot), (44, d.dx), (45, d.dy)]);
                        if let Some(s) = &d.text {
                            self.s(9, s);
                        }
                    }
                }
            }
            self.s(0, "ENDTAB");
        }
        self.table("LAYER");
        for (_, l) in t.layers.java_order() {
            self.s(0, "LAYER");
            self.s(2, if l.name.is_empty() { "0" } else { &l.name });
            self.i(70, l.frozen as i32 | (l.locked as i32) << 2);
            self.i(62, if l.off { -l.color } else { l.color });
            if let Some(c) = l.true_color {
                self.i(420, c);
            }
            if let Some(lt) = t.ltypes.get(l.ltype) {
                self.s(6, &lt.name);
            }
            if l.lineweight >= 0 {
                self.out.extra(extra::LAYER_LINEWEIGHT, &l.lineweight.to_string());
            }
            if l.no_plot {
                self.out.extra(290, "0");
            }
            for app in ["AcCmTransparency", "AcAecLayerStandard"] {
                let list: Vec<&Xdata> = t.xdata(&l.xdata, app).collect();
                if !list.is_empty() {
                    self.out.extra(1001, app);
                }
                for x in list {
                    match x {
                        Xdata::Text(s) => self.out.extra(1000, s),
                        Xdata::Int(v) => self.out.extra(1071, &v.to_string()),
                        Xdata::Other => {}
                    }
                }
            }
        }
        self.s(0, "ENDTAB");
        if !t.styles.items.is_empty() {
            self.table("STYLE");
            for (_, st) in &t.styles.items {
                self.s(0, "STYLE");
                self.s(2, &st.name);
                self.i(70, st.shape as i32 | (st.vertical as i32) << 2);
                self.ds(&[(40, st.height), (41, st.width), (50, to_degrees(st.oblique))]);
                self.i(71, st.generation as i32);
                self.s(3, &st.font);
                self.s(4, &st.big_font);
            }
            self.s(0, "ENDTAB");
        }
        self.s(0, "ENDSEC");
        self.t = t;
    }

    fn blocks(&mut self) {
        self.section("BLOCKS");
        let is_layout = |b: &BlockHeader| {
            let n = b.name.to_uppercase();
            n == "*MODEL_SPACE" || n.starts_with("*PAPER_SPACE")
        };
        let list: Vec<_> =
            self.t.blocks.java_order().into_iter().filter(|(_, b)| !b.xref && !is_layout(b)).map(|(h, b)| (*h, b.base)).collect();
        for (h, base) in list {
            self.s(0, "BLOCK");
            let name = self.t.block_name(h);
            self.s(2, &name);
            self.ds(&[(10, base[0]), (20, base[1])]);
            if self.t.is_dynamic(h) {
                self.out.extra(extra::DYNAMIC, "");
            }
            for k in self.children(h) {
                if let Some(e) = self.decode(k) {
                    self.entity(&e);
                }
            }
            self.s(0, "ENDBLK");
        }
        self.s(0, "ENDSEC");
    }

    fn model(&mut self) {
        self.section("ENTITIES");
        // eşit adım, düzenli sırayla çizilmiş nesnelerde desen yapar: sıra karıştırılır (splitmix64)
        let chosen = |k: usize| {
            let z = (k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let z = (z ^ z >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            (z ^ z >> 31) % self.step as u64 == 0
        };
        let model: Vec<usize> = (0..self.ix.entries.len()).filter(|k| self.ix.entries[*k].mode == 2 && chosen(*k)).collect();
        for k in model {
            if let Some(e) = self.decode(k) {
                self.entity(&e);
            }
        }
        self.s(0, "ENDSEC");
    }

    /// XCLIP: sözlük zinciri ve kullanılan sınırlar (DXF'teki yapının aynısı).
    fn clips(&mut self) {
        if self.used_filters.is_empty() {
            return;
        }
        let t = std::mem::take(&mut self.t);
        self.section("OBJECTS");
        let mut done = vec![];
        for (k, x) in std::mem::take(&mut self.ix.with_dict) {
            let (Some(d), Some(clip)) = (t.dicts.get(&x), t.clip_of(x)) else { continue };
            if done.contains(&x) || self.decode(k).is_none() {
                continue;
            }
            done.push(x);
            self.s(0, "DICTIONARY");
            self.s(5, &hex(x));
            for (_, h) in d.names.iter().zip(&d.items).filter(|(n, _)| n.eq_ignore_ascii_case("ACAD_FILTER")) {
                self.s(3, "ACAD_FILTER");
                self.s(360, &hex(*h));
            }
            self.s(0, "DICTIONARY");
            self.s(5, &hex(d.find("ACAD_FILTER").unwrap_or(0)));
            self.s(3, "SPATIAL");
            self.s(360, &hex(clip));
        }
        for h in std::mem::take(&mut self.used_filters) {
            let Some(f) = t.filters.get(&h) else { continue };
            self.s(0, "SPATIAL_FILTER");
            self.s(5, &hex(h));
            self.s(100, "AcDbFilter");
            self.s(100, "AcDbSpatialFilter");
            self.i(70, f.pts.len() as i32);
            for p in &f.pts {
                self.ds(&[(10, p[0]), (20, p[1])]);
            }
            let (n, o) = (f.normal, f.origin);
            self.ds(&[(210, n[0]), (220, n[1]), (230, n[2]), (11, o[0]), (21, o[1]), (31, o[2])]);
            self.i(71, f.display);
            for (flag, code, v) in [(72, 40, f.front), (73, 41, f.back)] {
                self.i(flag, v.is_some() as i32);
                if let Some(v) = v {
                    self.d(code, v);
                }
            }
            f.matrices.iter().for_each(|v| self.d(40, *v));
        }
        self.s(0, "ENDSEC");
    }

    // ------------------------------------------------------------------ varlıklar

    fn decode(&self, k: usize) -> Option<Ent> {
        let b = self.f.object(self.ix.entries[k].offset)?;
        Object::open(self.f, &b).ok()??.entity().ok()
    }

    /// Sahibin nesnelerinin dizin sıraları (dosya sırasıyla).
    fn children(&self, owner: u64) -> Vec<usize> {
        let a = self.ix.children.partition_point(|c| c.0 < owner);
        self.ix.children[a..].iter().take_while(|c| c.0 == owner).map(|c| c.1 as usize).collect()
    }

    fn head(&mut self, kind: &str, c: &Common) {
        self.out.g(0, kind);
        self.layer(c);
        self.color(c);
        if c.lineweight >= 0 || c.lineweight < -1 && self.out.full() {
            self.i(370, c.lineweight);
        }
        match c.lt_flag {
            1 => self.s(6, "ByBlock"),
            2 => self.s(6, "Continuous"),
            3 => {
                if let Some(l) = self.t.ltypes.get(c.ltype) {
                    self.out.g(6, &l.name);
                }
            }
            _ => {}
        }
        if (c.lt_scale - 1.0).abs() > 1e-9 && c.lt_scale > 0.0 {
            self.d(48, c.lt_scale);
        }
        if let Some(v) = c.transparency {
            self.out.extra(440, &v.to_string());
        }
        for x in self.t.xdata(&c.xdata, "PEGAXCAD") {
            match x {
                Xdata::Text(s) => self.out.extra(extra::DATA, s),
                Xdata::Int(v) => self.out.extra(440, &v.to_string()),
                Xdata::Other => {}
            }
        }
    }
    fn color(&mut self, c: &Common) {
        if c.color != 256 {
            self.i(62, c.color);
        }
        if let Some(c) = c.true_color {
            self.i(420, c);
        }
    }
    fn layer(&mut self, c: &Common) {
        self.out.g(8, self.t.layer_name(c.layer));
    }

    fn codes(&mut self, e: &Ent) {
        for (c, v) in &e.codes {
            match v {
                V::F(v) => self.d(*c, *v),
                V::I(v) => self.i(*c, *v),
                V::S(v) => self.s(*c, v),
            }
        }
        self.elevation(e.flat_z);
        for (c, v) in &e.more {
            self.out.extra(*c, &v.to_string());
        }
    }
    fn elevation(&mut self, z: f64) {
        if z != 0.0 && z.is_finite() {
            self.out.extra(extra::ELEVATION, &z.to_string());
        }
    }

    fn plain(&mut self, kind: &str, e: &Ent) {
        self.head(kind, &e.c);
        self.codes(e);
    }

    fn entity(&mut self, e: &Ent) {
        if e.c.invisible {
            return;
        }
        match e.kind {
            Type::Line => self.plain("LINE", e),
            Type::Arc => self.plain("ARC", e),
            Type::Circle => self.plain("CIRCLE", e),
            Type::Point => self.plain("POINT", e),
            Type::Ellipse => self.plain("ELLIPSE", e),
            Type::Spline => self.plain("SPLINE", e),
            Type::Ray if self.out.full() => self.plain("RAY", e),
            Type::XLine if self.out.full() => self.plain("XLINE", e),
            Type::Face3d => self.plain("3DFACE", e),
            Type::Solid => self.plain("SOLID", e),
            Type::Trace => self.plain("TRACE", e),
            Type::LwPolyline => self.plain("LWPOLYLINE", e),
            Type::Leader => self.plain("LEADER", e),
            Type::Text | Type::MText => {
                self.plain(if e.kind == Type::Text { "TEXT" } else { "MTEXT" }, e);
                if let Some(s) = self.t.styles.get(e.style) {
                    self.out.g(7, &s.name);
                }
            }
            Type::Attdef if self.out.full() => {
                self.plain("ATTDEF", e);
                self.s(2, &e.name);
                self.s(3, &e.prompt);
                self.i(70, e.flags);
                if let Some(s) = self.t.styles.get(e.style) {
                    self.out.g(7, &s.name);
                }
            }
            Type::Ole2Frame => {
                if !e.ole.is_empty() {
                    crate::ole::write(&e.ole, self.out, self.t.layer_name(e.c.layer));
                }
            }
            Type::Insert | Type::MInsert => self.insert(e),
            Type::Dimension => {
                if self.t.blocks.get(e.block).is_some() {
                    self.head("DIMENSION", &e.c);
                    let n = self.t.block_name(e.block);
                    self.s(2, &n);
                }
            }
            Type::PolylinePface | Type::PolylineMesh => self.mesh(e),
            Type::Polyline2d | Type::Polyline3d => self.polyline(e),
            Type::Hatch => {
                if let Some(h) = &e.hatch {
                    self.hatch(e, h);
                }
            }
            _ => {}
        }
    }

    fn insert(&mut self, e: &Ent) {
        if self.t.blocks.get(e.block).is_none() {
            return;
        }
        self.head("INSERT", &e.c);
        let n = self.t.block_name(e.block);
        self.s(2, &n);
        self.codes(e);
        if let Some(h) = self.t.clip_of(e.c.xdic) {
            if !self.used_filters.contains(&h) {
                self.used_filters.push(h);
            }
            self.s(102, "{ACAD_XDICTIONARY");
            self.s(360, &hex(e.c.xdic));
            self.s(102, "}");
        }
        // öznitelikler görüntülemede yazıdır
        for k in self.children(e.c.handle) {
            if self.ix.entries[k].kind != Type::Attrib {
                continue;
            }
            // görünmez özniteliği hakem atar; belgede gizli durur ve kaydedilir
            let Some(a) = self.decode(k).filter(|a| a.flags & 1 == 0 || self.out.full()) else { continue };
            self.s(0, "TEXT");
            self.layer(&a.c);
            self.color(&a.c);
            self.codes(&a);
            self.out.extra(extra::TAG, &a.name.replace(['\r', '\n'], " "));
            if a.flags != 0 {
                self.out.extra(extra::ATTRIB_FLAGS, &a.flags.to_string());
            }
            if let Some(s) = self.t.styles.get(a.style) {
                self.out.extra(extra::STYLE, &s.name);
            }
        }
    }

    fn vertex(&mut self, layer: u64, p: [f64; 3], flags: i32) {
        self.s(0, "VERTEX");
        self.out.g(8, self.t.layer_name(layer));
        self.ds(&[(10, p[0]), (20, p[1]), (30, p[2])]);
        self.i(70, flags);
    }

    /// Çok yüzlü (64) ve ızgara (16) ağ.
    fn mesh(&mut self, e: &Ent) {
        let (faces, pts): (Vec<_>, Vec<_>) = self
            .vertices(e)
            .into_iter()
            .filter(|v| matches!(v.kind, Type::VertexPface | Type::VertexMesh | Type::VertexPfaceFace))
            .partition(|v| v.kind == Type::VertexPfaceFace);
        let pface = e.kind == Type::PolylinePface;
        if pts.is_empty() || pface && faces.is_empty() {
            return;
        }
        self.head("POLYLINE", &e.c);
        self.i(66, 1);
        self.ds(&[(10, 0.0), (20, 0.0), (30, 0.0)]);
        if pface {
            self.i(70, 64);
            self.i(71, pts.len() as i32);
            self.i(72, faces.len() as i32);
        } else {
            self.i(70, 16 | e.flags & 33);
            self.codes(e);
        }
        for v in &pts {
            self.vertex(e.c.layer, [v.v[0], v.v[1], v.v[2]], if pface { 192 } else { 64 });
        }
        for f in &faces {
            self.vertex(e.c.layer, [0.0; 3], 128);
            self.codes(f);
        }
        self.s(0, "SEQEND");
    }

    fn polyline(&mut self, e: &Ent) {
        let flat = e.kind == Type::Polyline2d;
        if flat && e.flags & (16 | 64) != 0 {
            return;
        }
        let verts = self.vertices(e);
        if verts.len() < 2 {
            return;
        }
        if !flat && verts.iter().any(|v| v.v[2] != 0.0) {
            // kotlu köşeler: 3B çoklu çizgi
            self.head("POLYLINE", &e.c);
            self.i(66, 1);
            self.ds(&[(10, 0.0), (20, 0.0), (30, 0.0)]);
            self.i(70, 8 | e.flags & 1);
            for v in &verts {
                self.vertex(e.c.layer, [v.v[0], v.v[1], v.v[2]], 32);
            }
            self.s(0, "SEQEND");
            return;
        }
        self.head("LWPOLYLINE", &e.c);
        self.i(70, e.flags & 1);
        for v in &verts {
            self.ds(&[(10, v.v[0]), (20, v.v[1])]);
            if flat && v.v[3] != 0.0 {
                self.d(42, v.v[3]);
            }
        }
        let n = e.normal;
        if n[0].abs() > 1e-9 || n[1].abs() > 1e-9 {
            self.ds(&[(210, n[0]), (220, n[1]), (230, n[2])]);
            if e.elevation != 0.0 {
                self.d(38, e.elevation);
            }
        } else if n[2] < 0.0 {
            self.d(230, n[2]);
            self.elevation(-e.elevation);
        } else {
            self.elevation(e.elevation);
        }
    }

    /// POLYLINE köşeleri: ilk köşeden bağlantılarla; zincir kopuksa tutamaç sırasıyla. Eğri denetim noktaları (16) atlanır.
    fn vertices(&self, p: &Ent) -> Vec<Rc<Ent>> {
        let valid = |e: &Ent| e.kind.is_vertex() && e.vflags & 16 == 0;
        if let Some(list) = &p.owned {
            return list.iter().filter_map(|h| self.find(*h)).filter(valid).map(Rc::new).collect();
        }
        let mut owned: Vec<Rc<Ent>> = self
            .children(p.c.handle)
            .into_iter()
            .filter(|k| self.ix.entries[*k].kind.is_vertex())
            .filter_map(|k| self.decode(k))
            .filter(valid)
            .map(Rc::new)
            .collect();
        if owned.is_empty() {
            return owned;
        }
        let at: HashMap<u64, usize> = owned.iter().enumerate().map(|(i, e)| (e.c.handle, i)).collect();
        let mut chain = Vec::with_capacity(owned.len());
        let mut h = p.vertices[0];
        for _ in 0..owned.len() + 2 {
            if h == 0 {
                break;
            }
            // sahibi başka görünen köşe de zinciri sürdürür
            let Some(v) = at.get(&h).map(|k| owned[*k].clone()).or_else(|| self.find(h).map(Rc::new)) else { break };
            let next = if v.c.no_links { h.wrapping_add(1) } else { v.c.next };
            if valid(&v) {
                chain.push(v);
            }
            if h == p.vertices[1] {
                break;
            }
            h = next;
        }
        if chain.len() == at.len() {
            return chain;
        }
        owned.sort_by_key(|e| e.c.handle);
        owned
    }

    /// Tutamaçla varlık .
    fn find(&self, h: u64) -> Option<Ent> {
        let e = &self.ix.entries;
        let k = if self.ix.sorted { e.binary_search_by_key(&h, |e| e.handle).ok()? } else { e.iter().position(|e| e.handle == h)? };
        self.decode(k)
    }

    fn hatch(&mut self, e: &Ent, h: &HatchData) {
        // sınırlar görüntülemede ayrıca çizgidir
        for p in &h.paths {
            self.head("LWPOLYLINE", &e.c);
            self.out.extra(extra::DERIVED, "");
            self.i(70, p.closed as i32);
            for q in &p.pts {
                self.ds(&[(10, q[0]), (20, q[1])]);
                if q[2] != 0.0 {
                    self.d(42, q[2]);
                }
            }
        }
        let paths = || h.paths.iter().filter(|p| p.pts.len() >= 3);
        if paths().next().is_none() {
            return;
        }
        self.head("HATCH", &e.c);
        let default = if h.solid { "SOLID" } else { "USER" };
        self.s(2, if h.name.is_empty() { default } else { &h.name });
        self.i(70, (h.solid || h.gradient.is_some()) as i32);
        self.i(91, paths().count() as i32);
        for p in paths() {
            self.i(92, 2 | p.flags & 0x1D); // 1 dış, 16 en dış, 4 türetilmiş
            self.i(72, 0);
            self.i(73, 1);
            self.i(93, p.pts.len() as i32);
            for q in &p.pts {
                self.ds(&[(10, q[0]), (20, q[1])]);
            }
        }
        self.i(75, h.style);
        self.i(76, h.kind);
        if let Some(lines) = h.lines.as_ref().filter(|_| !h.solid && h.gradient.is_none()) {
            self.ds(&[(52, to_degrees(h.angle)), (41, h.scale)]);
            self.i(77, 0);
            self.i(78, lines.len() as i32);
            for l in lines {
                self.ds(&[(53, to_degrees(l[0])), (43, l[1]), (44, l[2]), (45, l[3]), (46, l[4])]);
                self.i(79, l.len() as i32 - 5);
                l[5..].iter().for_each(|v| self.d(49, *v));
            }
        }
        if let Some(c) = h.gradient {
            self.i(450, 1);
            self.i(421, c);
        }
    }
}
