//! DWG nesneleri: tablolar, sözlükler, bloklar ve varlıklar.

use super::bits::{crc, encode_1254, BitWriter};
use super::file::dimension_defaults;
use crate::object::LINEWEIGHTS;
use pegax_geom::math::{atan2, cos, sin, to_degrees, to_radians};
use pegax_geom::{Affine, Nurbs};
use pegax_model::color::aci;
use pegax_model::document::BY_BLOCK;
use pegax_model::export::{block_name, det, java_order, sym_name, Color, Ent, Model, Shape, Space, Text, POINT_FIELDS};
use pegax_model::hatch::Hatch;
use pegax_model::text::{eq_ignore_case, sym_key};
use pegax_model::{EntityTable, Kind, LineTypeRecord, NameId, TextStyle};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// Sabit tanıtıcılar.
pub mod ids {
    pub const BLOCK_CTL: u64 = 1;
    pub const LAYER_CTL: u64 = 2;
    pub const STYLE_CTL: u64 = 3;
    pub const LTYPE_CTL: u64 = 5;
    pub const VIEW_CTL: u64 = 6;
    pub const UCS_CTL: u64 = 7;
    pub const VPORT_CTL: u64 = 8;
    pub const APPID_CTL: u64 = 9;
    pub const DIMSTYLE_CTL: u64 = 0xA;
    pub const VX_CTL: u64 = 0xB;
    pub const ROOT: u64 = 0xC;
    pub const GROUPS: u64 = 0xD;
    pub const PLOT_STYLES: u64 = 0xE;
    pub const PLOT_NORMAL: u64 = 0xF;
    pub const LAYER0: u64 = 0x10;
    pub const STANDARD: u64 = 0x11;
    pub const APPID_ACAD: u64 = 0x12;
    pub const APPID_OWN: u64 = 0x13;
    pub const LT_BYBLOCK: u64 = 0x14;
    pub const LT_BYLAYER: u64 = 0x15;
    pub const LT_CONTINUOUS: u64 = 0x16;
    pub const MLINE_DICT: u64 = 0x17;
    pub const MLINE_STYLE: u64 = 0x18;
    pub const PLOT_SETTINGS: u64 = 0x19;
    pub const LAYOUTS: u64 = 0x1A;
    pub const APPID_TRANSPARENCY: u64 = 0x1B;
    pub const APPID_DESCRIPTION: u64 = 0x1C;
    pub const MODEL: u64 = 0x1F;
    pub const MODEL_BEGIN: u64 = 0x20;
    pub const MODEL_END: u64 = 0x21;
    pub const MODEL_LAYOUT: u64 = 0x22;
    pub const PAPER: u64 = 0x23;
    pub const PAPER_BEGIN: u64 = 0x24;
    pub const PAPER_END: u64 = 0x25;
    pub const PAPER_LAYOUT: u64 = 0x26;
    pub const DIM_STANDARD: u64 = 0x27;
    pub const VPORT: u64 = 0x28;
    /// Çizime özgü nesneler buradan başlar.
    pub const FIRST_FREE: u64 = 0x30;
}

const WDFLT: i32 = 500;
const PLACEHOLDER: i32 = 501;
const LAYOUT: i32 = 502;
const SPATIAL_FILTER: i32 = 503;
/// Sınıf numarası, DXF adı, C++ adı.
pub const CLASSES: [(i32, &str, &str); 4] = [
    (WDFLT, "ACDBDICTIONARYWDFLT", "AcDbDictionaryWithDefault"),
    (PLACEHOLDER, "ACDBPLACEHOLDER", "AcDbPlaceHolder"),
    (LAYOUT, "LAYOUT", "AcDbLayout"),
    (SPATIAL_FILTER, "SPATIAL_FILTER", "AcDbSpatialFilter"),
];
/// Sınıfın türü: varlık değil, nesne.
pub const CLASS_OBJECT: i32 = 499;

/// Nesne türleri (R2000).
mod ty {
    pub const TEXT: i32 = 1;
    pub const ATTRIB: i32 = 2;
    pub const ATTDEF: i32 = 3;
    pub const BLOCK: i32 = 4;
    pub const ENDBLK: i32 = 5;
    pub const SEQEND: i32 = 6;
    pub const INSERT: i32 = 7;
    pub const VERTEX_3D: i32 = 11;
    pub const POLYLINE_3D: i32 = 16;
    pub const ARC: i32 = 17;
    pub const CIRCLE: i32 = 18;
    pub const LINE: i32 = 19;
    pub const POINT: i32 = 27;
    pub const FACE3D: i32 = 28;
    pub const SOLID: i32 = 31;
    pub const ELLIPSE: i32 = 35;
    pub const SPLINE: i32 = 36;
    pub const RAY: i32 = 40;
    pub const XLINE: i32 = 41;
    pub const DICTIONARY: i32 = 42;
    pub const MTEXT: i32 = 44;
    pub const LWPOLYLINE: i32 = 77;
    pub const HATCH: i32 = 78;
}

/// Kimlik matrisi (3×4, satır sıralı).
const IDENTITY: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// Kodlanmış nesneler. Üretildikleri sırayla tek tamponda, tanıtıcıya göre erişilir.
pub struct Objects {
    data: Vec<u8>,
    /// tanıtıcı → tampondaki yer (boşsa nesne yok)
    at: Vec<Range<usize>>,
    /// sıradaki boş tanıtıcı
    pub next: u64,
    main: BitWriter,
    handles: BitWriter,
    /// sıradaki nesnenin genişletilmiş verisi: uygulama, kodlu değerler
    xdata: Vec<(u64, Vec<u8>)>,
}

impl Objects {
    fn new() -> Self {
        Objects {
            data: vec![],
            at: vec![],
            next: ids::FIRST_FREE,
            main: BitWriter::default(),
            handles: BitWriter::default(),
            xdata: vec![],
        }
    }
    fn new_handle(&mut self) -> u64 {
        self.next += 1;
        self.next - 1
    }

    /// Tanıtıcı sırasıyla (dosyadaki düzen).
    pub fn iter(&self) -> impl Iterator<Item = (u64, &[u8])> {
        self.at.iter().enumerate().filter(|(_, r)| !r.is_empty()).map(|(h, r)| (h as u64, &self.data[r.clone()]))
    }

    /// Boyut, veri (bit alanı + tanıtıcılar) ve CRC.
    fn object(&mut self, kind: i32, h: u64, f: impl FnOnce(&mut BitWriter, &mut BitWriter)) {
        let (o, hs) = (&mut self.main, &mut self.handles);
        o.clear();
        hs.clear();
        o.bs(kind);
        let size_at = o.len();
        o.rl(0);
        o.h(0, h);
        for (app, v) in self.xdata.drain(..) {
            o.bs(v.len() as i32);
            o.h(5, app);
            o.raw(&v);
        }
        o.bs(0);
        f(o, hs);
        o.patch_rl(size_at, o.len() as u32);
        o.append(hs);

        let from = self.data.len();
        let n = o.bytes().len();
        if n < 0x8000 {
            self.data.extend((n as u16).to_le_bytes());
        } else {
            self.data.extend((n as u16 | 0x8000).to_le_bytes());
            self.data.extend(((n >> 15) as u16).to_le_bytes());
        }
        self.data.extend(o.bytes());
        let c = crc(&self.data[from..]);
        self.data.extend(c.to_le_bytes());
        let k = h as usize;
        if self.at.len() <= k {
            self.at.resize(k + 1, 0..0);
        }
        self.at[k] = from..self.data.len();
    }

    /// Varlık olmayan nesne.
    fn record(&mut self, kind: i32, h: u64, owner: u64, f: impl FnOnce(&mut BitWriter, &mut BitWriter)) {
        self.object(kind, h, |o, hs| {
            o.bl(0);
            hs.h(4, owner);
            hs.h(3, 0);
            f(o, hs);
        });
    }

    fn entity(&mut self, kind: i32, h: u64, c: &Common, f: impl FnOnce(&mut BitWriter, &mut BitWriter)) {
        self.object(kind, h, |o, hs| {
            o.bit(false); // grafik yok
            o.bb(c.mode);
            if c.mode == 0 {
                hs.h(4, c.owner);
            }
            o.bl(0);
            hs.h(3, c.dict);
            o.bit(false);
            hs.h(4, c.prev);
            hs.h(4, c.next);
            o.bs(c.color);
            o.bd(c.lt_scale);
            hs.h(5, c.layer);
            let (flag, lt) = c.linetype;
            o.bb(flag);
            if flag == 3 {
                hs.h(5, lt);
            }
            o.bb(0); // çizim stili katmandan
            o.bs(0); // görünür
            o.rc(c.lineweight);
            f(o, hs);
        });
    }

    fn table_record(&mut self, kind: i32, h: u64, ctl: u64, name: &str, f: impl FnOnce(&mut BitWriter, &mut BitWriter)) {
        self.record(kind, h, ctl, |o, hs| {
            o.tv(name);
            o.bit(true);
            o.bs(0);
            o.bit(false);
            hs.h(5, 0);
            f(o, hs);
        });
    }

    fn control(&mut self, kind: i32, h: u64, entries: &[u64], hard: &[u64]) {
        self.record(kind, h, 0, |o, hs| {
            o.bl(entries.len() as i32);
            if kind == 68 {
                o.rc(0);
            }
            entries.iter().for_each(|x| hs.h(2, *x));
            hard.iter().for_each(|x| hs.h(3, *x));
        });
    }

    fn dictionary(&mut self, h: u64, owner: u64, hard: bool, items: &[(&str, u64)], default: Option<u64>) {
        self.record(if default.is_some() { WDFLT } else { ty::DICTIONARY }, h, owner, |o, hs| {
            o.bl(items.len() as i32);
            o.bs(1);
            o.rc(hard as u8);
            items.iter().for_each(|(k, _)| o.tv(k));
            items.iter().for_each(|(_, v)| hs.h(2, *v));
            if let Some(d) = default {
                hs.h(5, d);
            }
        });
    }

    fn linetype(&mut self, h: u64, name: &str, l: Option<&LineTypeRecord>) {
        let dashes = l.map_or(&[][..], |l| &l.dashes);
        self.table_record(57, h, ids::LTYPE_CTL, name, |o, hs| {
            o.tv(l.map_or(if h == ids::LT_CONTINUOUS { "Solid line" } else { "" }, |l| &l.description));
            o.bd(l.map_or(0.0, |l| l.total));
            o.rc(b'A');
            o.rc(dashes.len() as u8);
            // yazılı öğenin yazısı 256 baytlık alanda durur, şekil numarası oradaki yeridir
            let mut area: Vec<u8> = vec![];
            for (k, d) in dashes.iter().enumerate() {
                o.bd(*d);
                let own = l.and_then(|l| l.elements.get(k)).filter(|e| e.flags & 2 != 0);
                if let Some((e, t)) = own.and_then(|e| Some((e, encode_1254(e.text.as_deref()?)))).filter(|t| area.len() + t.1.len() < 255)
                {
                    o.bs(area.len() as i32);
                    area.extend_from_slice(&t);
                    area.push(0);
                    o.rds(&[e.dx, e.dy]);
                    o.bds(&[e.scale, e.rot]);
                    o.bs(e.flags & 3);
                    hs.h(5, ids::STANDARD);
                    continue;
                }
                o.bs(0);
                o.rds(&[0.0, 0.0]);
                o.bds(&[1.0, 0.0]);
                o.bs(0);
                hs.h(5, 0);
            }
            area.resize(256, 0);
            o.raw(&area);
        });
    }

    fn layout(&mut self, h: u64, name: &str, tab: i32, block: u64, flags: i32, ext: &[f64; 4]) {
        const PAPER: &str = "ISO_A3_(420.00_x_297.00_MM)";
        self.record(LAYOUT, h, ids::LAYOUTS, |o, hs| {
            o.tv("none_device");
            o.tv(PAPER);
            o.bs(flags);
            o.bds(&[7.5, 20.0, 7.5, 20.0, 420.0, 297.0]);
            o.tv(PAPER);
            o.bds(&[0.0, 0.0]);
            [1, 0, if tab == 0 { 0 } else { 5 }].into_iter().for_each(|v| o.bs(v));
            o.bds(&[0.0; 4]);
            o.tv("");
            o.bds(&[1.0, 1.0]);
            o.tv("");
            o.bs(0);
            o.bds(&[1.0, 0.0, 0.0]);
            o.tv(name);
            o.bs(tab);
            o.bs(1);
            o.bds(&[0.0; 3]);
            o.rds(&[0.0, 0.0, 420.0, 297.0]);
            o.bds(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
            o.bs(0);
            o.bds(&[ext[0], ext[1], 0.0, ext[2], ext[3], 0.0]);
            hs.h(4, block);
            hs.h(4, 0);
            hs.h(5, 0);
            hs.h(5, 0);
        });
    }

    fn block(&mut self, b: &BlockIds, name: &str, items: &[Item], inserts: &[u64], layout: u64, mode: u8) {
        self.table_record(49, b.header, ids::BLOCK_CTL, name, |o, hs| {
            // adsız, öznitelik tanımı var, dış başvuru…
            (0..5).for_each(|k| o.bit(k == 1 && items.iter().any(|i| i.define)));
            o.bds(&[0.0; 3]);
            o.tv("");
            inserts.iter().for_each(|_| o.rc(1));
            o.rc(0);
            o.tv("");
            o.bl(0);
            hs.h(3, b.begin);
            hs.h(4, items.first().map_or(0, |i| i.h));
            hs.h(4, items.last().map_or(0, |i| i.h));
            hs.h(3, b.end);
            inserts.iter().for_each(|x| hs.h(4, *x));
            hs.h(5, layout);
        });
        let c = Common {
            mode,
            owner: b.header,
            prev: 0,
            next: 0,
            layer: ids::LAYER0,
            color: 256,
            linetype: (0, 0),
            lt_scale: 1.0,
            lineweight: 29,
            dict: 0,
        };
        self.entity(ty::BLOCK, b.begin, &c, |o, _| o.tv(name));
        self.entity(ty::ENDBLK, b.end, &c, |_, _| {});
    }
}

/// Varlıkların ortak alanları.
#[derive(Clone, Copy)]
struct Common {
    /// 0 sahibi var, 1 kâğıt alanı, 2 model alanı
    mode: u8,
    owner: u64,
    prev: u64,
    next: u64,
    layer: u64,
    color: i32,
    /// 0 katmandan, 1 bloktan, 2 sürekli, 3 tanıtıcıyla
    linetype: (u8, u64),
    lt_scale: f64,
    lineweight: u8,
    dict: u64,
}

struct BlockIds {
    header: u64,
    begin: u64,
    end: u64,
}

/// Yazılacak varlık. Tanıtıcılar içerikten önce verilir: önceki/sonraki bağları ve bloğun yerleşim listesi gerekir.
struct Item {
    h: u64,
    /// uzaydaki sıra
    ent: u32,
    /// ağın kaçıncı yüzü ya da tanımsız taramanın kaçıncı çizgisi
    part: u32,
    /// `Plan::attribs` aralığı
    attribs: Range<u32>,
    /// öznitelik tanımı
    define: bool,
}

#[derive(Default)]
struct Plan {
    items: Vec<Item>,
    attribs: Vec<u32>,
}

pub struct Writer<'m, 'a> {
    m: &'m Model<'a>,
    pub objects: Objects,
    /// katman sırası → tanıtıcı
    layers: Vec<u64>,
    /// ad anahtarı → tanıtıcı
    linetypes: HashMap<String, u64>,
    styles: HashMap<String, u64>,
    blocks: HashMap<String, BlockIds>,
    /// blok adı → yerleşimleri
    inserts: HashMap<String, Vec<u64>>,
    linetype_refs: HashMap<NameId, (u8, u64)>,
    /// ARGB → ACI
    colors: HashMap<i32, i32>,
    /// yazılan varlık sayısı
    pub written: usize,
}

impl<'m, 'a> Writer<'m, 'a> {
    /// Bütün nesneleri üretir. `ext`: çizim kapsamı, `view`: açılış görünümünün merkezi ve yüksekliği.
    pub fn run(m: &'m Model<'a>, ext: &[f64; 4], view: [f64; 3]) -> Self {
        let mut w = Writer {
            m,
            objects: Objects::new(),
            layers: vec![],
            linetypes: HashMap::new(),
            styles: HashMap::new(),
            blocks: HashMap::new(),
            inserts: HashMap::new(),
            linetype_refs: HashMap::new(),
            colors: HashMap::new(),
            written: 0,
        };
        let layers = w.assign_layers();
        let linetypes = w.assign_linetypes();
        let styles = w.assign_styles();
        let blocks = w.assign_blocks();

        let model = m.space();
        let model_plan = w.plan(&model);
        let plans: Vec<_> = blocks.iter().map(|(_, s)| s.map(|s| w.plan(&s)).unwrap_or_default()).collect();

        let headers: Vec<u64> = blocks.iter().map(|(k, _)| w.blocks[k].header).collect();
        let apps = apps(m);
        let o = &mut w.objects;
        for (h, name) in &apps {
            o.table_record(67, *h, ids::APPID_CTL, name, |o, _| o.rc(0));
        }
        o.control(48, ids::BLOCK_CTL, &headers, &[ids::MODEL, ids::PAPER]);
        o.control(50, ids::LAYER_CTL, &layers.iter().map(|x| x.0).collect::<Vec<_>>(), &[]);
        o.control(52, ids::STYLE_CTL, &styles.iter().map(|x| x.1).collect::<Vec<_>>(), &[]);
        let mut lts = vec![ids::LT_CONTINUOUS];
        lts.extend(linetypes.iter().map(|x| x.1));
        o.control(56, ids::LTYPE_CTL, &lts, &[ids::LT_BYBLOCK, ids::LT_BYLAYER]);
        o.control(60, ids::VIEW_CTL, &[], &[]);
        o.control(62, ids::UCS_CTL, &[], &[]);
        o.control(64, ids::VPORT_CTL, &[ids::VPORT], &[]);
        let apps: Vec<u64> = std::iter::once(ids::APPID_ACAD).chain(apps.iter().map(|a| a.0)).collect();
        o.control(66, ids::APPID_CTL, &apps, &[]);
        o.control(68, ids::DIMSTYLE_CTL, &[ids::DIM_STANDARD], &[]);
        o.control(70, ids::VX_CTL, &[], &[]);
        w.dictionaries();
        for (h, k, name) in &layers {
            w.layer(*h, *k, name);
        }
        for (key, h, st) in &styles {
            w.style(*h, key, st);
        }
        let o = &mut w.objects;
        o.linetype(ids::LT_BYBLOCK, "ByBlock", None);
        o.linetype(ids::LT_BYLAYER, "ByLayer", None);
        o.linetype(ids::LT_CONTINUOUS, "Continuous", None);
        for (l, h) in &linetypes {
            o.linetype(*h, &sym_name(&l.name), Some(l));
        }
        w.fixed_records(view);

        let o = &mut w.objects;
        let space = BlockIds { header: ids::MODEL, begin: ids::MODEL_BEGIN, end: ids::MODEL_END };
        o.block(&space, "*Model_Space", &model_plan.items, &[], ids::MODEL_LAYOUT, 2);
        let space = BlockIds { header: ids::PAPER, begin: ids::PAPER_BEGIN, end: ids::PAPER_END };
        o.block(&space, "*Paper_Space", &[], &[], ids::PAPER_LAYOUT, 1);
        o.layout(ids::MODEL_LAYOUT, "Model", 0, ids::MODEL, 1712, ext);
        o.layout(ids::PAPER_LAYOUT, "Layout1", 1, ids::PAPER, 688, &[0.0; 4]);
        for ((key, space), plan) in blocks.iter().zip(&plans) {
            let b = &w.blocks[key];
            let header = b.header;
            w.objects.block(b, key, &plan.items, w.inserts.get(key).map_or(&[], |v| v), 0, 0);
            if let Some(s) = space {
                w.items(s, plan, 0, header);
            }
        }
        w.items(&model, &model_plan, 2, ids::MODEL);
        w
    }

    // ------------------------------------------------------------------ tanıtıcı dağıtımı

    /// (tanıtıcı, katman sırası, ad). Dosya adı kurallarıyla aynı ada düşen katmanlar birleşir.
    fn assign_layers(&mut self) -> Vec<(u64, usize, String)> {
        let mut by_key = HashMap::from([("0".to_owned(), 0usize)]);
        let mut out = vec![(ids::LAYER0, 0, "0".to_owned())];
        for k in 0..self.m.layers.len() {
            let name = self.m.layer_name(k);
            let key = sym_key(&name);
            if key == "0" {
                out[0] = (ids::LAYER0, k, name);
                self.layers.push(ids::LAYER0);
            } else if let Some(i) = by_key.get(&key) {
                self.layers.push(out[*i].0);
            } else {
                let h = self.objects.new_handle();
                by_key.insert(key, out.len());
                out.push((h, k, name));
                self.layers.push(h);
            }
        }
        out
    }

    fn assign_linetypes(&mut self) -> Vec<(&'a LineTypeRecord, u64)> {
        for (k, h) in [("BYBLOCK", ids::LT_BYBLOCK), ("BYLAYER", ids::LT_BYLAYER), ("CONTINUOUS", ids::LT_CONTINUOUS)] {
            self.linetypes.insert(k.to_owned(), h);
        }
        let mut out = vec![];
        for l in &self.m.doc.line_type_records {
            let key = sym_key(&sym_name(&l.name));
            if !self.linetypes.contains_key(&key) {
                let h = self.objects.new_handle();
                self.linetypes.insert(key, h);
                out.push((l, h));
            }
        }
        out
    }

    /// (anahtar, tanıtıcı, stil): Standard, tablodakiler, sonra yazılarda geçip tabloda olmayanlar.
    fn assign_styles(&mut self) -> Vec<(String, u64, TextStyle)> {
        let doc = self.m.doc;
        let plain = |name: &str| TextStyle {
            name: name.to_owned(),
            font: "txt".to_owned(),
            big_font: String::new(),
            height: 0.0,
            width: 1.0,
            oblique: 0.0,
            flags: 0,
            generation: 0,
        };
        let standard = doc.styles.iter().find(|s| sym_key(&s.name) == "STANDARD").cloned().unwrap_or_else(|| plain("Standard"));
        let mut out = vec![("STANDARD".to_owned(), standard)];
        let mut have = HashSet::from(["STANDARD".to_owned()]);
        for s in &doc.styles {
            let key = sym_key(&sym_name(&s.name));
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
        out.into_iter()
            .map(|(k, s)| {
                let h = if k == "STANDARD" { ids::STANDARD } else { self.objects.new_handle() };
                self.styles.insert(k.clone(), h);
                (k, h, s)
            })
            .collect()
    }

    /// Kullanılan bloklar, iç içe olanlar dahil: (dosyadaki ad, içerik).
    fn assign_blocks(&mut self) -> Vec<(String, Option<Space<'a>>)> {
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
        if !self.m.doc.reduced {
            // yerleşimi olmayan adlı tanım da dosyada kalır (blok kütüphanesi)
            let mut idle: Vec<&str> =
                self.m.doc.blocks().iter().filter(|b| !b.gone && !b.name.starts_with('*')).map(|b| b.name.as_str()).collect();
            idle.retain(|n| !used.iter().any(|u| u == n));
            used.extend(idle.into_iter().map(str::to_owned));
        }
        let mut k = 0;
        while k < used.len() {
            if let Some(s) = self.m.block(&used[k]) {
                names(&s, &mut used);
            }
            k += 1;
        }
        let mut out = vec![];
        for src in used {
            let name = block_name(&src);
            if !self.blocks.contains_key(&name) {
                let o = &mut self.objects;
                let b = BlockIds { header: o.new_handle(), begin: o.new_handle(), end: o.new_handle() };
                self.blocks.insert(name.clone(), b);
                out.push((name, self.m.block(&src)));
            }
        }
        out
    }

    fn plan(&mut self, s: &Space<'a>) -> Plan {
        let mut p = Plan::default();
        // öznitelikler dosyada kendi yerleşiminden sonra gelir; `None`: yerleşimin kendisi yazılmıyor
        let mut owner: Option<Option<usize>> = None;
        let mut buf = vec![];
        for i in s.start..s.end {
            self.m.convert(s, i, &mut buf);
            for (part, e) in buf.drain(..).enumerate() {
                let is_insert = matches!(e.shape, Shape::Insert { .. });
                if is_insert {
                    owner = Some(None);
                }
                if let (Some(_), Some(o)) = (e.tag, owner) {
                    if let Some(k) = o {
                        p.attribs.push(i as u32);
                        p.items[k].attribs.end += 1;
                    }
                    continue;
                }
                if !e.is_valid() {
                    continue;
                }
                let at = p.attribs.len() as u32;
                let mut add = |part: usize| {
                    let h = self.objects.new_handle();
                    let define = matches!(&e.shape, Shape::Text(t) if t.define.is_some());
                    p.items.push(Item { h, ent: i as u32, part: part as u32, attribs: at..at, define });
                    h
                };
                match &e.shape {
                    Shape::Hatch { hatch: None, outline, .. } => {
                        for (k, w) in outline.windows(4).step_by(2).enumerate() {
                            if !w[0].is_nan() && !w[2].is_nan() {
                                add(k);
                            }
                        }
                    }
                    Shape::Insert { name, .. } => {
                        let h = add(part);
                        self.inserts.entry(block_name(name)).or_default().push(h);
                        owner = Some(Some(p.items.len() - 1));
                    }
                    _ => {
                        add(part);
                    }
                }
            }
        }
        p
    }

    // ------------------------------------------------------------------ tablolar

    fn dictionaries(&mut self) {
        let o = &mut self.objects;
        let root = [
            ("ACAD_GROUP", ids::GROUPS),
            ("ACAD_LAYOUT", ids::LAYOUTS),
            ("ACAD_MLINESTYLE", ids::MLINE_DICT),
            ("ACAD_PLOTSETTINGS", ids::PLOT_SETTINGS),
            ("ACAD_PLOTSTYLENAME", ids::PLOT_STYLES),
        ];
        o.dictionary(ids::ROOT, 0, false, &root, None);
        o.dictionary(ids::GROUPS, ids::ROOT, false, &[], None);
        o.dictionary(ids::PLOT_STYLES, ids::ROOT, false, &[("Normal", ids::PLOT_NORMAL)], Some(ids::PLOT_NORMAL));
        o.record(PLACEHOLDER, ids::PLOT_NORMAL, ids::PLOT_STYLES, |_, _| {});
        o.dictionary(ids::MLINE_DICT, ids::ROOT, false, &[("Standard", ids::MLINE_STYLE)], None);
        o.record(73, ids::MLINE_STYLE, ids::MLINE_DICT, |o, _| {
            o.tv("Standard");
            o.tv("");
            o.bs(0);
            o.bs(256);
            o.bds(&[std::f64::consts::FRAC_PI_2; 2]);
            o.rc(2);
            for offset in [0.5, -0.5] {
                o.bd(offset);
                o.bs(256);
                o.bs(32767);
            }
        });
        o.dictionary(ids::PLOT_SETTINGS, ids::ROOT, false, &[], None);
        o.dictionary(ids::LAYOUTS, ids::ROOT, false, &[("Layout1", ids::PAPER_LAYOUT), ("Model", ids::MODEL_LAYOUT)], None);
    }

    fn layer(&mut self, h: u64, k: usize, name: &str) {
        let l = &self.m.layers[k];
        let color = self.nearest(l.color);
        let lt = l.linetype.as_ref().and_then(|t| self.linetypes.get(&sym_key(&self.m.linetype_name(t))));
        let lt = lt.copied().unwrap_or(ids::LT_CONTINUOUS);
        let mut x = vec![];
        if l.more.transparency > 0 {
            x.push((ids::APPID_TRANSPARENCY, long(opacity(l.more.transparency as i8))));
        }
        if !l.more.description.is_empty() {
            x.push((ids::APPID_DESCRIPTION, [short_text(""), short_text(&l.more.description)].concat()));
        }
        self.objects.xdata = x;
        self.objects.table_record(51, h, ids::LAYER_CTL, name, |o, hs| {
            let lw = if l.lineweight >= 0 { l.lineweight } else { -3 };
            let mut f = (lineweight_index(lw) as i32) << 5;
            if !l.visible {
                f |= 2;
            }
            if l.locked {
                f |= 8;
            }
            if l.more.frozen && !self.m.doc.reduced {
                f |= 1;
            }
            if !l.more.no_plot && !eq_ignore_case(name, "Defpoints") {
                f |= 16; // çizdirilir
            }
            o.bs(f);
            o.bs(if l.visible { color } else { -color });
            hs.h(5, ids::PLOT_NORMAL);
            hs.h(5, lt);
        });
    }

    fn style(&mut self, h: u64, key: &str, s: &TextStyle) {
        let name = if key == "STANDARD" { "Standard".to_owned() } else { sym_name(&s.name) };
        self.objects.table_record(53, h, ids::STYLE_CTL, &name, |o, _| {
            o.bit(s.flags & 1 != 0);
            o.bit(s.flags & 4 != 0);
            o.bds(&[s.height, if s.width > 0.0 { s.width } else { 1.0 }, to_radians(s.oblique)]);
            o.rc(s.generation as u8);
            o.bd(2.5);
            o.tv(if s.font.is_empty() { "txt" } else { &s.font });
            o.tv(&s.big_font);
        });
    }

    fn fixed_records(&mut self, [cx, cy, height]: [f64; 3]) {
        let o = &mut self.objects;
        o.table_record(67, ids::APPID_ACAD, ids::APPID_CTL, "ACAD", |o, _| o.rc(0));
        o.table_record(69, ids::DIM_STANDARD, ids::DIMSTYLE_CTL, "Standard", |o, hs| {
            o.tv("");
            o.tv("");
            dimension_defaults(o);
            o.bs(-2);
            o.bs(-2);
            o.bit(false);
            hs.h(5, ids::STANDARD);
            (0..4).for_each(|_| hs.h(5, 0));
        });
        o.table_record(65, ids::VPORT, ids::VPORT_CTL, "*Active", |o, hs| {
            o.bds(&[height, height * 1.34]);
            o.rds(&[cx, cy]);
            o.bds(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 50.0, 0.0, 0.0]);
            o.bb(0);
            o.bb(0);
            o.rc(0);
            o.rds(&[0.0, 0.0, 1.0, 1.0]);
            o.bit(false);
            o.bs(1000);
            o.bit(true);
            o.bb(3);
            o.bit(false);
            o.rds(&[10.0, 10.0]);
            o.bit(false);
            o.bit(false);
            o.bs(0);
            o.bd(0.0);
            o.rds(&[0.0, 0.0, 10.0, 10.0]);
            o.bit(false);
            o.bit(true);
            o.bds(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
            o.bs(0);
            hs.h(5, 0);
            hs.h(5, 0);
        });
    }

    // ------------------------------------------------------------------ varlıklar

    /// En yakın ACI (kareli RGB uzaklığı; eşitlikte küçük numara).
    fn nearest(&mut self, argb: i32) -> i32 {
        *self.colors.entry(argb).or_insert_with(|| {
            let rgb = |c: i32| [c >> 16 & 255, c >> 8 & 255, c & 255];
            let a = rgb(argb);
            let dist = |i: &i32| rgb(aci(*i)).iter().zip(a).map(|(x, y)| (x - y) * (x - y)).sum::<i32>();
            (1..=255).min_by_key(dist).unwrap_or(7)
        })
    }

    fn common(&mut self, e: &Ent, mode: u8, owner: u64, prev: u64, next: u64) -> Common {
        let linetype = if e.linetype == NameId::NONE {
            (0, 0)
        } else if let Some(r) = self.linetype_refs.get(&e.linetype) {
            *r
        } else {
            let name = self.m.linetype_name(self.m.doc.name(e.linetype).unwrap_or(""));
            let r = match name.as_str() {
                n if eq_ignore_case(n, "ByLayer") => (0, 0),
                n if eq_ignore_case(n, "ByBlock") => (1, 0),
                n if eq_ignore_case(n, "Continuous") => (2, 0),
                n => self.linetypes.get(&sym_key(n)).map_or((2, 0), |h| (3, *h)),
            };
            self.linetype_refs.insert(e.linetype, r);
            r
        };
        Common {
            mode,
            owner,
            prev,
            next,
            layer: self.layers[self.m.layer(e.layer)],
            color: match e.color {
                Color::ByLayer => 256,
                Color::ByBlock => 0,
                Color::Rgb(c) => self.nearest(c),
            },
            linetype,
            lt_scale: Some(e.linetype_scale).filter(|s| *s > 0.0 && s.is_finite()).unwrap_or(1.0),
            lineweight: lineweight_index(e.lineweight),
            dict: 0,
        }
    }

    fn style_handle(&self, id: NameId) -> u64 {
        let Some(n) = self.m.doc.name(id) else { return ids::STANDARD };
        self.styles.get(&sym_key(&sym_name(n))).copied().unwrap_or(ids::STANDARD)
    }

    fn items(&mut self, s: &Space<'a>, plan: &Plan, mode: u8, owner: u64) {
        let handle = |i: Option<&Item>| i.map_or(0, |i| i.h);
        // ağın yüzleri ve tanımsız taramanın çizgileri arka arkaya gelir: nesne bir kez çevrilir
        let mut cur: (u32, Vec<Ent>) = (u32::MAX, vec![]);
        for (k, it) in plan.items.iter().enumerate() {
            if cur.0 != it.ent || cur.1.is_empty() {
                cur.0 = it.ent;
                cur.1.clear();
                self.m.convert(s, it.ent as usize, &mut cur.1);
            }
            let raw = matches!(cur.1[0].shape, Shape::Hatch { hatch: None, .. });
            let e = &cur.1[if raw { 0 } else { it.part as usize }];
            let prev = if k > 0 { plan.items[k - 1].h } else { 0 };
            let c = self.common(e, mode, owner, prev, handle(plan.items.get(k + 1)));
            self.objects.xdata = own_data(e);
            self.item(s, e, it, c, &plan.attribs[it.attribs.start as usize..it.attribs.end as usize]);
            self.written += 1;
        }
    }

    fn item(&mut self, s: &Space<'a>, e: &Ent<'a>, it: &Item, c: Common, attribs: &[u32]) {
        let (h, n) = (it.h, e.n());
        let o = &mut self.objects;
        match &e.shape {
            Shape::Point => o.entity(ty::POINT, h, &c, |o, _| {
                o.bds(&e.p);
                o.bt();
                o.be();
                o.bd(0.0);
            }),
            Shape::Line => o.entity(ty::LINE, h, &c, |o, _| line(o, &e.p)),
            Shape::Hatch { hatch: None, outline, .. } => {
                let q = &outline[2 * it.part as usize..][..4];
                o.entity(ty::LINE, h, &c, |o, _| line(o, &[q[0], q[1], 0.0, q[2], q[3], 0.0]));
            }
            Shape::Hatch { hatch: Some(x), tf, .. } => o.entity(ty::HATCH, h, &c, |o, _| hatch(o, x, tf, e.z(0))),
            Shape::Circle { r } => o.entity(ty::CIRCLE, h, &c, |o, _| {
                o.bds(&e.p);
                o.bd(*r);
                o.bt();
                o.be();
            }),
            Shape::Arc { r, start, end } => o.entity(ty::ARC, h, &c, |o, _| {
                o.bds(&e.p);
                o.bd(*r);
                o.bt();
                o.be();
                o.bds(&[to_radians(*start), to_radians(*end)]);
            }),
            Shape::Face => o.entity(ty::FACE3D, h, &c, |o, _| {
                o.bit(true); // görünmez kenar yok
                let z = e.z(0);
                o.bit(z == 0.0);
                o.rds(&e.p[..2]);
                if z != 0.0 {
                    o.rd(z);
                }
                for k in 1..4 {
                    let (a, b) = (3 * k.min(n - 1), 3 * (k - 1).min(n - 1));
                    (0..3).for_each(|q| o.dd(e.p[a + q], e.p[b + q]));
                }
            }),
            Shape::Path { solid: true, .. } if n == 4 => o.entity(ty::SOLID, h, &c, |o, _| {
                o.bt();
                o.bd(e.z(0));
                [0, 1, 3, 2].iter().for_each(|k| o.rds(&[e.x(*k), e.y(*k)]));
                o.be();
            }),
            Shape::Ellipse { axis, ratio, t } => o.entity(ty::ELLIPSE, h, &c, |o, _| {
                o.bds(&e.p);
                o.bds(axis);
                o.bds(&[0.0, 0.0, 1.0, *ratio, t[0], t[1]]);
            }),
            Shape::Curve { curve, closed } => o.entity(ty::SPLINE, h, &c, |o, _| spline(o, curve, *closed)),
            Shape::Ray { d, both } => o.entity(if *both { ty::XLINE } else { ty::RAY }, h, &c, |o, _| {
                o.bds(&e.p);
                o.bds(d);
            }),
            Shape::Path { closed, bulge, width, widths, .. } => {
                if (0..n).all(|k| (e.z(k) - e.z(0)).abs() < 1e-9) {
                    o.entity(ty::LWPOLYLINE, h, &c, |o, _| lwpolyline(o, e, *closed, bulge, *width, widths));
                } else {
                    self.polyline3d(e, *closed, h, &c);
                }
            }
            Shape::Text(t) => {
                let style = self.style_handle(t.style);
                let tabs = self.m.curves;
                if let Some((tag, prompt)) = t.define {
                    let tag = attribute_tag(tag);
                    self.objects.entity(ty::ATTDEF, h, &c, |o, hs| {
                        text(o, e, t);
                        o.tv(&tag);
                        o.bs(0);
                        o.rc(t.flags as u8);
                        o.tv(prompt);
                        hs.h(5, style);
                    });
                    return;
                }
                let kind = if t.mtext.is_some() { ty::MTEXT } else { ty::TEXT };
                self.objects.entity(kind, h, &c, |o, hs| {
                    if t.mtext.is_some() {
                        mtext(o, e, t, tabs);
                    } else {
                        text(o, e, t);
                    }
                    hs.h(5, style);
                    if t.mtext.is_some() {
                        let sp = t.mtext.map_or(1.0, |m| m.line_spacing);
                        o.bs(1);
                        o.bd(if sp > 0.0 && sp.is_finite() { sp } else { 1.0 });
                        o.bit(false);
                    }
                });
            }
            Shape::Insert { .. } => self.insert(s, e, h, c, attribs),
        }
    }

    fn polyline3d(&mut self, e: &Ent, closed: bool, h: u64, c: &Common) {
        let o = &mut self.objects;
        let n = e.n() as u64;
        let first = o.next;
        let (last, end) = (first + n - 1, first + n);
        o.next += n + 1;
        o.entity(ty::POLYLINE_3D, h, c, |o, hs| {
            o.rc(0);
            o.rc(closed as u8);
            hs.h(4, first);
            hs.h(4, last);
            hs.h(3, end);
        });
        let own = Common { mode: 0, owner: h, prev: 0, next: 0, ..*c };
        for (v, q) in (first..end).zip(e.p.chunks_exact(3)) {
            let c = Common { prev: if v > first { v - 1 } else { 0 }, next: if v < last { v + 1 } else { 0 }, ..own };
            o.entity(ty::VERTEX_3D, v, &c, |o, _| {
                o.rc(32);
                o.bds(q);
            });
        }
        o.entity(ty::SEQEND, end, &own, |_, _| {});
    }

    fn insert(&mut self, s: &Space<'a>, e: &Ent<'a>, h: u64, c: Common, attribs: &[u32]) {
        let Shape::Insert { name, sx, sy, rot, clip } = &e.shape else { return };
        let block = self.blocks.get(&block_name(name)).map_or(0, |b| b.header);
        let n = attribs.len() as u64;
        let first = self.objects.next;
        let end = first + n;
        self.objects.next += if n > 0 { n + 1 } else { 0 };
        let clip = clip.as_deref().and_then(clip_polygon);
        let dict = if clip.is_some() { self.objects.new_handle() } else { 0 };
        self.objects.entity(ty::INSERT, h, &Common { dict, ..c }, |o, hs| {
            o.bds(&e.p);
            let scale = |s: f64| if s != 0.0 && s.is_finite() { s } else { 1.0 };
            match (scale(*sx), scale(*sy)) {
                (1.0, 1.0) => o.bb(3),
                (1.0, sy) => {
                    o.bb(1);
                    o.dd(sy, 1.0);
                    o.dd(1.0, 1.0);
                }
                (sx, sy) => {
                    o.bb(0);
                    o.rd(sx);
                    o.dd(sy, sx);
                    o.dd(1.0, sx);
                }
            }
            o.bds(&[to_radians(*rot), 0.0, 0.0, 1.0]);
            o.bit(n > 0);
            hs.h(5, block);
            if n > 0 {
                hs.h(4, first);
                hs.h(4, end - 1);
                hs.h(3, end);
            }
        });
        let mut buf = vec![];
        for (a, i) in (first..end).zip(attribs) {
            self.m.convert(s, *i as usize, &mut buf);
            let Some(x) = buf.pop() else { continue };
            let Shape::Text(t) = &x.shape else { continue };
            let c = self.common(&x, 0, h, if a > first { a - 1 } else { 0 }, if a + 1 < end { a + 1 } else { 0 });
            let tag = attribute_tag(x.tag.and_then(|t| self.m.doc.name(t)).unwrap_or(""));
            let style = self.style_handle(t.style);
            self.objects.xdata = own_data(&x);
            self.objects.entity(ty::ATTRIB, a, &c, |o, hs| {
                text(o, &x, t);
                o.tv(&tag);
                o.bs(0);
                o.rc(t.flags as u8);
                hs.h(5, style);
            });
        }
        let o = &mut self.objects;
        if let Some(p) = clip {
            // XCLIP: yerleşimin sözlüğü → ACAD_FILTER → SPATIAL → SPATIAL_FILTER (blok koordinatında sınır)
            let (filters, filter) = (o.new_handle(), o.new_handle());
            o.dictionary(dict, h, true, &[("ACAD_FILTER", filters)], None);
            o.dictionary(filters, dict, true, &[("SPATIAL", filter)], None);
            o.record(SPATIAL_FILTER, filter, filters, |o, _| {
                o.bs((p.len() / 2) as i32);
                o.rds(p);
                o.bds(&[0.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
                [1, 0, 0].into_iter().for_each(|v| o.bs(v));
                o.bds(&IDENTITY);
                o.bds(&IDENTITY);
            });
        }
        if n > 0 {
            o.entity(ty::SEQEND, end, &Common { mode: 0, owner: h, prev: 0, next: 0, ..c }, |_, _| {});
        }
    }
}

/// Etikette boşluk olmaz.
fn attribute_tag(s: &str) -> String {
    sym_name(s).replace(' ', "_")
}

/// Genişletilmiş verisi yazılacak uygulamalar; yoksa dosya hakeminkiyle aynı kalır.
fn apps(m: &Model) -> Vec<(u64, &'static str)> {
    let mut out = vec![];
    let named = |t: &&EntityTable| m.curves && t.iter().any(|e| e.kind() == Kind::Point && e.str(0).or(e.str(1)).is_some());
    if [&m.doc.entities, &m.doc.block_entities].iter().any(|t| t.has_own() || named(t)) {
        out.push((ids::APPID_OWN, "PEGAXCAD"));
    }
    if m.layers.iter().any(|l| l.more.transparency > 0) {
        out.push((ids::APPID_TRANSPARENCY, "AcCmTransparency"));
    }
    if m.layers.iter().any(|l| !l.more.description.is_empty()) {
        out.push((ids::APPID_DESCRIPTION, "AcAecLayerStandard"));
    }
    out
}
/// DXF 440 değeri.
fn opacity(v: i8) -> i32 {
    match v {
        BY_BLOCK => 0x0100_0000,
        v => 0x0200_0000 | (255.0 - v as f64 * 2.55).round() as i32,
    }
}
/// 1071
fn long(v: i32) -> Vec<u8> {
    [&[71][..], &v.to_le_bytes()].concat()
}
/// 1000: en çok 255 bayt; kod sayfası dosyanınki (windows-1254).
fn short_text(s: &str) -> Vec<u8> {
    let b = encode_1254(s);
    let b = &b[..b.len().min(255)];
    [&[0, b.len() as u8, 33, 0][..], b].concat()
}
/// R2000'de alanı olmayan saydamlık ve kullanıcı alanları, programın kendi genişletilmiş verisinde.
fn own_data(e: &Ent) -> Vec<(u64, Vec<u8>)> {
    let mut v = e.transparency.map_or(vec![], |t| long(opacity(t)));
    let names = e.point.into_iter().flat_map(|i| POINT_FIELDS.into_iter().zip([i.name, i.code])).filter(|f| !f.1.is_empty());
    for (k, x) in names.chain(e.data.iter().map(|(k, x)| (k.as_str(), x.as_str()))) {
        let t = short_text(&format!("{k}={x}"));
        // bir nesnenin genişletilmiş verisi 16 KB'ı aşamaz
        if v.len() + t.len() > 16_000 {
            break;
        }
        v.extend(t);
    }
    if v.is_empty() {
        vec![]
    } else {
        vec![(ids::APPID_OWN, v)]
    }
}

/// En yakın standart kalınlığın sıra numarası; −1 katmandan, −2 bloktan, diğer eksiler varsayılan.
fn lineweight_index(v: i32) -> u8 {
    match v {
        -1 => 29,
        -2 => 30,
        ..0 => 31,
        _ => (0..LINEWEIGHTS.len()).min_by_key(|k| LINEWEIGHTS[*k].abs_diff(v)).unwrap_or(0) as u8,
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

fn line(o: &mut BitWriter, p: &[f64]) {
    let flat = p[2] == 0.0 && p[5] == 0.0;
    o.bit(flat);
    for k in 0..if flat { 2 } else { 3 } {
        o.rd(p[k]);
        o.dd(p[k + 3], p[k]);
    }
    o.bt();
    o.be();
}

/// TEXT / ATTRIB gövdesi: ilk bayt, varsayılan değerde olduğu için yazılmayan alanları gösterir.
fn text(o: &mut BitWriter, e: &Ent, t: &Text) {
    let aligned = t.h_align != 0 || t.v_align != 0;
    let p = t.first.filter(|_| aligned).unwrap_or([e.x(0), e.y(0), e.z(0)]);
    let (rot, oblique) = (to_radians(t.rot), to_radians(t.oblique));
    let wf = if t.width_factor > 0.0 && t.width_factor.is_finite() { t.width_factor } else { 1.0 };
    let skip = [p[2] == 0.0, !aligned, oblique == 0.0, rot == 0.0, wf == 1.0, true, t.h_align == 0, t.v_align == 0];
    o.rc(skip.iter().enumerate().map(|(k, v)| (*v as u8) << k).sum());
    if !skip[0] {
        o.rd(p[2]);
    }
    o.rds(&p[..2]);
    if aligned {
        o.dd(e.x(0), p[0]);
        o.dd(e.y(0), p[1]);
    }
    o.be();
    o.bt();
    if !skip[2] {
        o.rd(oblique);
    }
    if !skip[3] {
        o.rd(rot);
    }
    o.rd(if t.height > 0.0 { t.height } else { 1.0 });
    if !skip[4] {
        o.rd(wf);
    }
    o.tv(&t.text);
    if !skip[6] {
        o.bs(t.h_align);
    }
    if !skip[7] {
        o.bs(t.v_align);
    }
}

fn mtext(o: &mut BitWriter, e: &Ent, t: &Text, tabs: bool) {
    let Some(m) = &t.mtext else { return };
    let a = to_radians(t.rot);
    o.bds(&e.p);
    o.bds(&[0.0, 0.0, 1.0, cos(a), sin(a), 0.0]);
    o.bds(&[m.width.max(0.0), if t.height > 0.0 { t.height } else { 1.0 }]);
    o.bs(m.attach.clamp(1, 9));
    o.bs(1);
    o.bds(&[0.0, 0.0]);
    let raw = m.raw.replace('\r', "").replace('\n', "\\P");
    if tabs {
        o.tabbed(&raw);
    } else {
        o.tv(&raw);
    }
}

fn spline(o: &mut BitWriter, c: &Nurbs, closed: bool) {
    let weighted = c.ctrl.iter().any(|p| p[3] != 1.0);
    o.bl(1);
    o.bl(c.degree as i32);
    o.bit(weighted);
    o.bit(closed);
    o.bit(false);
    o.bds(&[1e-7, 1e-7]);
    o.bl(c.knots.len() as i32);
    o.bl(c.ctrl.len() as i32);
    o.bit(weighted);
    o.bds(&c.knots);
    c.ctrl.iter().for_each(|p| o.bds(&p[..if weighted { 4 } else { 3 }]));
}

fn lwpolyline(o: &mut BitWriter, e: &Ent, closed: bool, bulge: &[f64], width: f64, widths: &[f64]) {
    let widths = if widths.len() == 2 * e.n() { widths } else { &[] };
    let (n, z) = (e.n(), e.z(0));
    let flags = [(closed, 0x200), (width > 0.0, 4), (z != 0.0, 8), (!bulge.is_empty(), 0x10), (!widths.is_empty(), 0x20)];
    o.bs(flags.iter().filter(|f| f.0).map(|f| f.1).sum());
    if width > 0.0 {
        o.bd(width);
    }
    if z != 0.0 {
        o.bd(z);
    }
    o.bl(n as i32);
    if !bulge.is_empty() {
        o.bl(n as i32);
    }
    if !widths.is_empty() {
        o.bl(n as i32);
    }
    o.rds(&e.p[..2]);
    for k in 1..n {
        o.dd(e.x(k), e.x(k - 1));
        o.dd(e.y(k), e.y(k - 1));
    }
    o.bds(bulge);
    o.bds(widths);
}

fn hatch(o: &mut BitWriter, h: &Hatch, t: &Affine, z: f64) {
    o.bds(&[z, 0.0, 0.0, 1.0]);
    let name = match pegax_model::text::trim(&h.name) {
        "" if h.solid => "SOLID",
        "" => "USER",
        n => n,
    };
    o.tv(&sym_name(name));
    o.bit(h.solid);
    o.bit(false);
    o.bl(h.loops.len() as i32);
    for (l, flags) in h.loops.iter().zip(&h.loop_flags) {
        let mut n = l.len() / 2;
        if n >= 2 && l[0] == l[2 * n - 2] && l[1] == l[2 * n - 1] {
            n -= 1;
        }
        o.bl(2 | flags & 0x19);
        o.bit(false);
        o.bit(true);
        o.bl(n as i32);
        l[..2 * n].chunks_exact(2).for_each(|q| o.rds(&[t.x(q[0], q[1]), t.y(q[0], q[1])]));
        o.bl(0);
    }
    o.bs(h.style);
    o.bs(h.kind);
    if !h.solid {
        let (scale, rot) = (det(t).abs().sqrt(), to_degrees(atan2(t.b, t.a)));
        o.bds(&[to_radians(h.angle + rot), h.scale * scale]);
        o.bit(false);
        o.bs(h.lines.len() as i32);
        for l in &h.lines {
            o.bds(&[to_radians(l[0] + rot), t.x(l[1], l[2]), t.y(l[1], l[2])]);
            o.bds(&[t.a * l[3] + t.c * l[4], t.b * l[3] + t.d * l[4]]);
            o.bs(l.len() as i32 - 5);
            l[5..].iter().for_each(|d| o.bd(d * scale));
        }
    }
    o.bl(0); // tohum noktası yok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lineweights() {
        assert_eq!([-3, -2, -1, 0, 7, 25, 26, 300].map(lineweight_index), [31, 30, 29, 0, 1, 7, 7, 23]);
    }

    #[test]
    fn clip_drops_the_closing_point() {
        assert_eq!(clip_polygon(&[0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 0.0]).unwrap().len(), 6);
        assert_eq!(clip_polygon(&[0.0, 0.0, 0.0, 0.0]).unwrap().len(), 4);
        assert!(clip_polygon(&[0.0, 0.0]).is_none() && clip_polygon(&[0.0, 0.0, f64::NAN, 1.0]).is_none());
    }
}
