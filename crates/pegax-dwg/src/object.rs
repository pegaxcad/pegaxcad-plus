//! Nesne çözme (R13–2018). Grup kodlarının ekleniş sırası hakemle aynıdır; çıktı sırası odur.

use crate::bits::{utf16, Bad, Bits, Res};
use crate::file::{object_head, File, Version};
use crate::text::Charset;
use pegax_dxf::extra;
use pegax_geom::math::{atan2, cos, hypot, sin, to_degrees};
use pegax_model::color::aci;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Type {
    Text,
    Attrib,
    Attdef,
    Block,
    /// ENDBLK, SEQEND: içerikleri gerekmez
    End,
    Insert,
    MInsert,
    Vertex2d,
    Vertex3d,
    VertexMesh,
    VertexPface,
    VertexPfaceFace,
    Polyline2d,
    Polyline3d,
    PolylinePface,
    PolylineMesh,
    Arc,
    Circle,
    Line,
    Dimension,
    Point,
    Face3d,
    Solid,
    Trace,
    Ole2Frame,
    Ellipse,
    Spline,
    Ray,
    XLine,
    MText,
    Leader,
    LwPolyline,
    Hatch,
    Dictionary,
    BlockHeader,
    Layer,
    Style,
    Linetype,
    /// genişletilmiş verinin sahibi uygulama
    AppId,
    SpatialFilter,
    /// okunmayan varlık (3B katı, çoklu kılavuz, resim…): yalnız sayılır
    Unread,
}

impl Type {
    fn new(t: i32, f: &File) -> Option<Type> {
        use Type::*;
        Some(match t {
            1 => Text,
            2 => Attrib,
            3 => Attdef,
            4 => Block,
            5 | 6 => End,
            7 => Insert,
            8 => MInsert,
            10 => Vertex2d,
            11 => Vertex3d,
            12 => VertexMesh,
            13 => VertexPface,
            14 => VertexPfaceFace,
            15 => Polyline2d,
            16 => Polyline3d,
            17 => Arc,
            18 => Circle,
            19 => Line,
            20..=26 => Dimension,
            27 => Point,
            28 => Face3d,
            29 => PolylinePface,
            30 => PolylineMesh,
            31 => Solid,
            32 => Trace,
            35 => Ellipse,
            36 => Spline,
            42 => Dictionary,
            44 => MText,
            45 => Leader,
            49 => BlockHeader,
            51 => Layer,
            53 => Style,
            57 => Linetype,
            67 => AppId,
            74 => Ole2Frame,
            77 => LwPolyline,
            78 => Hatch,
            40 => Ray,
            41 => XLine,
            // SHAPE, VIEWPORT, REGION, 3DSOLID, BODY, TOLERANCE, MLINE
            33 | 34 | 37..=39 | 46 | 47 => Unread,
            500.. => match f.classes.get(&t)?.0.as_str() {
                "LWPOLYLINE" | "LWPLINE" => LwPolyline,
                "HATCH" => Hatch,
                "SPATIAL_FILTER" => SpatialFilter,
                "ACDBDICTIONARYWDFLT" => Dictionary,
                // AutoCAD tablosu blok yerleşimi gibi başlar; görüntüsü adsız *T bloğundadır
                "ACAD_TABLE" => Insert,
                _ if f.classes[&t].1 => Unread,
                _ => return None,
            },
            498 => Unread, // vekil varlık (yüklü olmayan bir uygulamanın nesnesi)
            _ => return None,
        })
    }

    pub fn is_vertex(self) -> bool {
        matches!(self, Type::Vertex2d | Type::Vertex3d | Type::VertexMesh | Type::VertexPface | Type::VertexPfaceFace)
    }
}

/// Bütün nesnelerin ortak alanları.
#[derive(Clone, Debug)]
pub struct Common {
    pub handle: u64,
    /// 0 sahibi tutamaçla (blok, INSERT, POLYLINE), 1 kâğıt alanı, 2 model alanı
    pub mode: u8,
    pub owner: u64,
    pub next: u64,
    /// komşu nesneler ardışık tutamaçlı
    pub no_links: bool,
    pub color: i32,
    /// 0xRRGGBB
    pub true_color: Option<i32>,
    pub layer: u64,
    pub invisible: bool,
    /// uzantı sözlüğü (XCLIP: ACAD_FILTER → SPATIAL)
    pub xdic: u64,
    /// 1/100 mm; −1 katmandan, −2 bloktan, −3 varsayılan
    pub lineweight: i32,
    /// 0 katmandan, 1 bloktan, 2 sürekli, 3 tutamaç
    pub lt_flag: u8,
    pub ltype: u64,
    pub lt_scale: f64,
    /// DXF 440
    pub transparency: Option<i32>,
    pub xdata: Vec<(u64, Xdata)>,
}

/// Genişletilmiş verinin bir parçası; önünde uygulamanın (APPID) tutamacı durur.
#[derive(Clone, Debug, PartialEq)]
pub enum Xdata {
    Text(String),
    Int(i32),
    Other,
}

pub enum V {
    F(f64),
    I(i32),
    S(String),
}

/// Varlık. `codes` doğrudan yazılan DXF grupları; diğerleri yazarken gereken alanlar.
pub struct Ent {
    pub c: Common,
    pub kind: Type,
    pub codes: Vec<(i32, V)>,
    /// INSERT / DIMENSION: blok tutamacı
    pub block: u64,
    pub style: u64,
    pub flags: i32,
    /// POLYLINE: ilk ve son köşe
    pub vertices: [u64; 2],
    /// 2004+ POLYLINE: köşelerin hepsi
    pub owned: Option<Vec<u64>>,
    pub elevation: f64,
    /// kayıtlara girmeyen kot (dünya z'si): bkz. [`pegax_dxf::extra::ELEVATION`]
    pub flat_z: f64,
    /// hakemin okumadığı değerler; [`pegax_dxf::extra`] kodlarıyla
    pub more: Vec<(i32, f64)>,
    pub normal: [f64; 3],
    /// VERTEX: x, y, z, bulge
    pub v: [f64; 4],
    pub vflags: i32,
    /// BLOCK adı
    pub name: String,
    /// öznitelik tanımının sorusu
    pub prompt: String,
    pub hatch: Option<Box<HatchData>>,
    pub ole: Vec<u8>,
}

#[derive(Default)]
pub struct HatchData {
    pub name: String,
    pub solid: bool,
    pub paths: Vec<Path>,
    pub style: i32,
    pub kind: i32,
    /// gradyan dolgunun ilk rengi (0xRRGGBB)
    pub gradient: Option<i32>,
    pub angle: f64,
    pub scale: f64,
    /// açı (rad), taban x/y, öteleme x/y, kesikler…
    pub lines: Option<Vec<Vec<f64>>>,
}

pub struct Path {
    /// x, y, bulge
    pub pts: Vec<[f64; 3]>,
    pub closed: bool,
    pub flags: i32,
}

pub struct Layer {
    pub name: String,
    pub color: i32,
    pub true_color: Option<i32>,
    pub off: bool,
    pub frozen: bool,
    pub locked: bool,
    pub lineweight: i32,
    pub ltype: u64,
    pub no_plot: bool,
    pub xdata: Vec<(u64, Xdata)>,
}

pub struct Style {
    pub name: String,
    pub shape: bool,
    pub vertical: bool,
    pub height: f64,
    pub width: f64,
    pub oblique: f64,
    pub generation: u8,
    pub font: String,
    pub big_font: String,
}

pub struct LType {
    pub name: String,
    pub desc: String,
    pub total: f64,
    pub dashes: Vec<Dash>,
}

pub struct Dash {
    pub len: f64,
    pub shape: i32,
    pub dx: f64,
    pub dy: f64,
    pub scale: f64,
    pub rot: f64,
    pub flags: i32,
    pub text: Option<String>,
}

pub struct BlockHeader {
    pub name: String,
    pub base: [f64; 3],
    pub xref: bool,
    pub anonymous: bool,
    /// uzantı sözlüğü
    pub xdic: u64,
}

/// Sözlük: ad → nesne tutamacı.
pub struct Dict {
    pub names: Vec<String>,
    pub items: Vec<u64>,
}

impl Dict {
    pub fn find(&self, name: &str) -> Option<u64> {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(name)).map(|i| self.items[i])
    }
}

/// XCLIP sınırı.
pub struct SpatialFilter {
    pub pts: Vec<[f64; 2]>,
    pub normal: [f64; 3],
    pub origin: [f64; 3],
    pub display: i32,
    pub front: Option<f64>,
    pub back: Option<f64>,
    /// ters blok dönüşümü, ardından sınır dönüşümü (3×4)
    pub matrices: Vec<f64>,
}

/// Tablo ve sözlük kayıtları.
pub enum Record {
    Layer(Layer),
    Style(Style),
    LType(LType),
    App(String),
    Block(BlockHeader),
    Dict(Dict),
    Filter(SpatialFilter),
}

/// Dosyadaki sıra numarasıyla çizgi kalınlıkları (1/100 mm).
pub const LINEWEIGHTS: [i32; 24] = [0, 5, 9, 13, 15, 18, 20, 25, 30, 35, 40, 50, 53, 60, 70, 80, 90, 100, 106, 120, 140, 158, 200, 211];

fn lineweight(i: u8) -> i32 {
    match i {
        30 => -2,
        31 => -3,
        _ => LINEWEIGHTS.get(i as usize).copied().unwrap_or(-1),
    }
}

/// Dosyadan gelen sayaç; sınır dışıysa nesne bozuktur.
fn count(n: i32, max: i32) -> Res<usize> {
    if (0..=max).contains(&n) {
        Ok(n as usize)
    } else {
        Err(Bad("geçersiz sayaç"))
    }
}

/// Tek nesnenin okuyucusu: veri akışı ve tutamaç akışı.
pub struct Object<'a> {
    pub kind: Type,
    version: Version,
    cs: &'a Charset,
    o: Bits<'a>,
    hs: Bits<'a>,
    /// 2007+ metin akışı; metin yoksa `None`
    tx: Option<Bits<'a>>,
    start: u64,
    /// son okunan nesnenin genişletilmiş verisi
    xdata: Vec<(u64, Xdata)>,
    /// son okunan kaydın uzantı sözlüğü
    xdic: u64,
}

impl<'a> Object<'a> {
    /// `b`: nesnenin kendi baytları ([`File::object`]). Gereksiz türde `None`.
    pub fn open(f: &'a File, b: &'a [u8]) -> Res<Option<Self>> {
        let Some((start, len, handle_bits)) = object_head(b, f.version)? else { return Ok(None) };
        let mut o = Bits::new(b, start);
        let kind = if f.version >= Version::R2010 {
            match o.bb()? {
                0 => o.rc()? as i32,
                1 => 0x1F0 + o.rc()? as i32,
                _ => o.rs()? & 0xFFFF,
            }
        } else {
            o.bs()?
        };
        let Some(kind) = Type::new(kind, f) else { return Ok(None) };
        let mut ob = Object { kind, version: f.version, cs: &f.charset, hs: o.clone(), o, tx: None, start, xdata: vec![], xdic: 0 };
        if f.version >= Version::R2010 {
            // sırasıyla veri, metin ve tutamaç akışları; sağlama dışarıda
            ob.hs.pos = ((len as u64 - 2) * 8).checked_sub(handle_bits).ok_or(Bad("tutamaç akışı"))?;
            ob.open_text()?;
        }
        Ok(Some(ob))
    }

    /// Metin akışı, tutamaç akışının hemen önünde biter.
    fn open_text(&mut self) -> Res<()> {
        let mut t = self.hs.clone();
        self.tx = t.seek_text(self.hs.pos.checked_sub(1).ok_or(Bad("metin akışı"))?)?.then_some(t);
        Ok(())
    }

    fn since(&self, v: Version) -> bool {
        self.version >= v
    }
    fn r14(&self) -> bool {
        self.version <= Version::R14
    }
    fn tv(&mut self) -> Res<String> {
        if self.version.unicode() {
            return self.tx.as_mut().map_or(Ok(String::new()), Bits::tv_utf16);
        }
        self.o.tv(self.cs)
    }

    /// Tutamaç ve genişletilmiş veri (EED): yalnız metin ve uzun tam sayılar alınır, ötekiler atlanır.
    fn data_common(&mut self) -> Res<u64> {
        if matches!(self.version, Version::R2000 | Version::R2004 | Version::R2007) {
            self.hs.pos = self.start + self.o.rlu()?;
            if self.version == Version::R2007 {
                self.open_text()?;
            }
        }
        let h = self.o.handle(0)?;
        loop {
            match self.o.bs()? {
                0 => return Ok(h),
                n if n < 0 => return Err(Bad("geçersiz EED")),
                n => {
                    let app = self.o.handle(0)?;
                    let end = self.o.pos + 8 * n as u64;
                    self.eed(app, end);
                    self.o.pos = end;
                }
            }
        }
    }

    /// Bilinmeyen tür görülünce kalanı bırakılır: boyu bilindiği için nesnenin gerisi yine okunur.
    fn eed(&mut self, app: u64, end: u64) {
        while self.o.pos < end {
            let Ok(code) = self.o.rc() else { return };
            let v = match code {
                0 => self.eed_text().map(Xdata::Text),
                2 => self.o.rc().map(|_| Xdata::Other),
                71 => self.o.rl().map(Xdata::Int),
                70 => self.o.rs().map(|_| Xdata::Other),
                40..=42 => self.o.rd().map(|_| Xdata::Other),
                _ => return,
            };
            match v {
                Ok(Xdata::Other) => {}
                Ok(v) if self.o.pos <= end => self.xdata.push((app, v)),
                _ => return,
            }
        }
    }
    fn eed_text(&mut self) -> Res<String> {
        if self.version.unicode() {
            let n = self.o.rs()? as u16;
            let v = (0..n).map(|_| Ok(self.o.rs()? as u16)).collect::<Res<Vec<u16>>>()?;
            return Ok(String::from_utf16_lossy(&v));
        }
        let n = self.o.rc()?;
        self.o.rs()?; // kod sayfası
        let b = (0..n).map(|_| self.o.rc()).collect::<Res<Vec<u8>>>()?;
        let t = self.cs.decode(&b);
        Ok(if t.contains("\\U+") { pegax_model::text::unescape_unicode(&t).into_owned() } else { t })
    }

    /// Reaktörler; uzantı sözlüğünü döndürür.
    fn reactors(&mut self) -> Res<u64> {
        for _ in 0..count(self.o.bl()?, 100_000)? {
            self.hs.handle(0)?;
        }
        let no_dict = self.since(Version::R2004) && self.o.bit()?;
        let dict = if no_dict { 0 } else { self.hs.handle(0)? };
        if self.since(Version::R2013) {
            self.o.bit()?; // ayrı ikili verisi var
        }
        Ok(dict)
    }

    /// CMC: (ACI, gerçek renk).
    fn cm_color(&mut self) -> Res<(i32, Option<i32>)> {
        let index = self.o.bs()?;
        if !self.since(Version::R2004) {
            return Ok((index, None));
        }
        let rgb = self.o.bl()?;
        let names = self.o.rc()?;
        for bit in [1, 2] {
            if names & bit != 0 {
                self.tv()?;
            }
        }
        Ok(if rgb as u32 == 0xC000_0000 {
            (256, None)
        } else if rgb & 0x0100_0000 != 0 {
            (rgb & 0xFF, None)
        } else {
            (7, Some(rgb & 0xFF_FFFF))
        })
    }

    /// 2004+ varlık rengi: üst bayt bayrak.
    fn entity_color(&mut self, c: &mut Common) -> Res<()> {
        let v = self.o.bs()?;
        let mut book = false;
        if v & 0x4000 != 0 {
            c.color = 0;
            book = true;
        } else if v & 0x8000 != 0 {
            c.color = 256;
            c.true_color = Some(self.o.bl()? & 0xFF_FFFF);
        } else {
            c.color = v & 0xFFF;
        }
        if v & 0x2000 != 0 {
            c.transparency = Some(self.o.bl()?);
        }
        if book {
            self.hs.handle(0)?;
        }
        Ok(())
    }

    /// Tablo/sözlük kaydının başı: tutamaç.
    fn record_common(&mut self) -> Res<u64> {
        let h = self.data_common()?;
        if self.r14() {
            self.hs.pos = self.start + self.o.rlu()?;
        }
        self.hs.handle(h)?; // sahip
        self.xdic = self.reactors()?;
        Ok(h)
    }

    pub fn entity_common(&mut self) -> Res<Common> {
        let handle = self.data_common()?;
        let mut c = Common {
            handle,
            mode: 2,
            owner: 0,
            next: 0,
            no_links: true,
            color: 256,
            true_color: None,
            layer: 0,
            invisible: false,
            xdic: 0,
            lineweight: -1,
            lt_flag: 0,
            ltype: 0,
            lt_scale: 1.0,
            transparency: None,
            xdata: std::mem::take(&mut self.xdata),
        };
        if self.o.bit()? {
            let n = if self.since(Version::R2010) { self.o.bll()? } else { self.o.rlu()? }; // önizleme görüntüsü
            self.o.skip_bytes(n);
        }
        if self.r14() {
            self.hs.pos = self.start + self.o.rlu()?;
        }
        c.mode = self.o.bb()?;
        if c.mode == 0 {
            c.owner = self.hs.handle(handle)?;
        }
        c.xdic = self.reactors()?;
        if self.r14() {
            c.layer = self.hs.handle(0)?;
            if !self.o.bit()? {
                self.hs.handle(0)?; // çizgi tipi: R13/R14'te kullanılmaz (hakemle aynı)
            }
        }
        c.no_links = self.since(Version::R2004) || self.o.bit()?;
        if !c.no_links {
            self.hs.handle(handle)?;
            c.next = self.hs.handle(handle)?;
        }
        if self.since(Version::R2004) {
            self.entity_color(&mut c)?;
        } else {
            c.color = self.o.bs()?;
        }
        c.lt_scale = self.o.bd()?;
        if self.r14() {
            c.invisible = self.o.bs()? & 1 == 1;
            return Ok(c);
        }
        c.layer = self.hs.handle(0)?;
        c.lt_flag = self.o.bb()?;
        if c.lt_flag == 3 {
            c.ltype = self.hs.handle(0)?;
        }
        if self.version.unicode() {
            if self.o.bb()? == 3 {
                self.hs.handle(0)?; // malzeme
            }
            self.o.rc()?; // gölge
        }
        if self.o.bb()? == 3 {
            self.hs.handle(0)?; // çizim stili
        }
        if self.since(Version::R2010) {
            for _ in 0..3 {
                if self.o.bit()? {
                    self.hs.handle(0)?; // görsel stil
                }
            }
        }
        c.invisible = self.o.bs()? & 1 == 1;
        c.lineweight = lineweight(self.o.rc()?);
        Ok(c)
    }

    // ------------------------------------------------------------------ tablolar

    /// Tablo ya da sözlük kaydı; varlıklarda `None`.
    pub fn record(&mut self) -> Res<Option<(u64, Record)>> {
        let read = match self.kind {
            Type::Layer => Self::layer,
            Type::Style => Self::style,
            Type::Linetype => Self::ltype,
            Type::AppId => |o: &mut Self| o.table_name().map(Record::App),
            Type::BlockHeader => Self::block_header,
            Type::Dictionary => Self::dictionary,
            Type::SpatialFilter => Self::spatial_filter,
            _ => return Ok(None),
        };
        let h = self.record_common()?;
        Ok(Some((h, read(self)?)))
    }

    /// Tablo kaydı adı ve dış başvuru alanları.
    fn table_name(&mut self) -> Res<String> {
        let name = self.tv()?;
        if self.version.unicode() {
            self.o.bs()?;
        } else {
            self.o.bit()?;
            self.o.bs()?;
            self.o.bit()?;
        }
        Ok(name)
    }

    fn layer(&mut self) -> Res<Record> {
        let name = self.table_name()?;
        let xdata = std::mem::take(&mut self.xdata);
        let (frozen, off, locked);
        let mut no_plot = false;
        let mut lw = -3;
        if self.r14() {
            frozen = self.o.bit()?;
            off = self.o.bit()?;
            self.o.bit()?;
            locked = self.o.bit()?;
        } else {
            let f = self.o.bs()?;
            (frozen, off, locked) = (f & 1 != 0, f & 2 != 0, f & 8 != 0);
            no_plot = f & 16 == 0;
            lw = lineweight((f >> 5 & 31) as u8);
        }
        let (color, true_color) = self.cm_color()?;
        // dış başvuru bloğu, (2000+) çizim stili, (2007+) malzeme, çizgi tipi
        let skip = 1 + !self.r14() as usize + self.version.unicode() as usize;
        let ltype = (0..skip).try_for_each(|_| self.hs.handle(0).map(drop)).and_then(|_| self.hs.handle(0)).unwrap_or(0);
        let aci = color.abs();
        Ok(Record::Layer(Layer {
            name,
            color: if (1..=255).contains(&aci) { aci } else { 7 },
            true_color,
            off: off || color < 0,
            frozen,
            locked,
            lineweight: lw,
            ltype,
            no_plot,
            xdata,
        }))
    }

    fn style(&mut self) -> Res<Record> {
        let name = self.table_name()?;
        let (shape, vertical) = (self.o.bit()?, self.o.bit()?);
        let (height, width, oblique) = (self.o.bd()?, self.o.bd()?, self.o.bd()?);
        let generation = self.o.rc()?;
        self.o.bd()?;
        let (font, big_font) = (self.tv()?, self.tv()?);
        Ok(Record::Style(Style { name, shape, vertical, height, width, oblique, generation, font, big_font }))
    }

    fn ltype(&mut self) -> Res<Record> {
        let name = self.table_name()?;
        let desc = self.tv()?;
        let total = self.o.bd()?;
        self.o.rc()?;
        let n = self.o.rc()?;
        let mut dashes = Vec::with_capacity(n as usize);
        for _ in 0..n {
            let (len, shape) = (self.o.bd()?, self.o.bs()?);
            let (dx, dy) = (self.o.rd()?, self.o.rd()?);
            let (scale, rot) = (self.o.bd()?, self.o.bd()?);
            dashes.push(Dash { len, shape, dx, dy, scale, rot, flags: self.o.bs()?, text: None });
        }
        // yazılar 256 baytlık alanda (2007+: yalnız yazı varsa, 512 bayt UTF-16); yazılı öğenin şekil numarası bayt kaydırmasıdır
        let wide = self.version.unicode();
        let size = match (wide, dashes.iter().any(|d| d.flags & 2 != 0)) {
            (false, _) => 256,
            (true, true) => 512,
            (true, false) => 0,
        };
        if let Ok(area) = self.o.bytes(size) {
            for d in dashes.iter_mut().filter(|d| d.flags & 2 != 0) {
                let Some(t) = usize::try_from(d.shape).ok().and_then(|k| area.get(k..)).filter(|t| !t.is_empty()) else { continue };
                d.text = Some(if wide {
                    let n = t.chunks_exact(2).take_while(|c| **c != [0, 0]).count();
                    utf16(&t[..2 * n])
                } else {
                    self.cs.decode(t.split(|b| *b == 0).next().unwrap_or(t))
                });
                d.shape = 0;
            }
        }
        Ok(Record::LType(LType { name, desc, total, dashes }))
    }

    fn block_header(&mut self) -> Res<Record> {
        let name = self.table_name()?;
        let anonymous = self.o.bit()?;
        self.o.bit()?;
        let (xref, overlay) = (self.o.bit()?, self.o.bit()?);
        if !self.r14() {
            self.o.bit()?;
        }
        if self.since(Version::R2004) && !xref && !overlay {
            self.o.bl()?; // nesne sayısı
        }
        Ok(Record::Block(BlockHeader { name, base: self.o.p3bd()?, xref: xref || overlay, anonymous, xdic: self.xdic }))
    }

    fn dictionary(&mut self) -> Res<Record> {
        let n = count(self.o.bl()?, 1_000_000)?;
        if !self.r14() {
            self.o.bs()?;
        }
        self.o.rc()?;
        let names = (0..n).map(|_| self.tv()).collect::<Res<_>>()?;
        let items = (0..n).map(|_| self.hs.handle(0)).collect::<Res<_>>()?;
        Ok(Record::Dict(Dict { names, items }))
    }

    fn spatial_filter(&mut self) -> Res<Record> {
        let o = &mut self.o;
        let n = count(o.bs()?, 100_000)?;
        let pts = (0..n).map(|_| o.p2rd()).collect::<Res<_>>()?;
        let (normal, origin) = (o.p3bd()?, o.p3bd()?);
        let display = o.bs()?;
        let mut plane = || Ok(if o.bs()? == 1 { Some(o.bd()?) } else { None });
        let (front, back) = (plane()?, plane()?);
        let matrices = (0..24).map(|_| o.bd()).collect::<Res<_>>()?;
        Ok(Record::Filter(SpatialFilter { pts, normal, origin, display, front, back, matrices }))
    }

    // ------------------------------------------------------------------ varlıklar

    pub fn entity(mut self) -> Res<Ent> {
        let c = self.entity_common()?;
        let mut e = Ent {
            c,
            kind: self.kind,
            codes: vec![],
            block: 0,
            style: 0,
            flags: 0,
            vertices: [0; 2],
            owned: None,
            elevation: 0.0,
            flat_z: 0.0,
            more: vec![],
            normal: [0.0, 0.0, 1.0],
            v: [0.0; 4],
            vflags: 0,
            name: String::new(),
            prompt: String::new(),
            hatch: None,
            ole: vec![],
        };
        self.body(&mut e)?;
        Ok(e)
    }

    fn thickness(&mut self) -> Res<()> {
        if self.r14() || !self.o.bit()? {
            self.o.bd()?;
        }
        Ok(())
    }
    fn extrusion(&mut self) -> Res<[f64; 3]> {
        if !self.r14() && self.o.bit()? {
            return Ok([0.0, 0.0, 1.0]);
        }
        self.o.p3bd()
    }

    fn body(&mut self, e: &mut Ent) -> Res<()> {
        let r14 = self.r14();
        match self.kind {
            Type::Line => {
                let o = &mut self.o;
                let (p, q);
                if r14 {
                    (p, q) = (o.p3bd()?, o.p3bd()?);
                } else {
                    let flat = o.bit()?;
                    let x1 = o.rd()?;
                    let x2 = o.dd(x1)?;
                    let y1 = o.rd()?;
                    let y2 = o.dd(y1)?;
                    let z1 = if flat { 0.0 } else { o.rd()? };
                    let z2 = if flat { 0.0 } else { o.dd(z1)? };
                    (p, q) = ([x1, y1, z1], [x2, y2, z2]);
                }
                for (k, p) in [p, q].iter().enumerate() {
                    let k = k as i32;
                    e.fs(&[(10 + k, p[0]), (20 + k, p[1])]);
                    if p[2] != 0.0 {
                        e.f(30 + k, p[2]);
                    }
                }
            }
            Type::Arc | Type::Circle => {
                let (p, r) = (self.o.p3bd()?, self.o.bd()?);
                self.thickness()?;
                let n = self.extrusion()?;
                e.fs(&[(10, p[0]), (20, p[1]), (40, r)]);
                if self.kind == Type::Arc {
                    e.f(50, to_degrees(self.o.bd()?));
                    e.f(51, to_degrees(self.o.bd()?));
                }
                e.normal(n, p[2], 30);
            }
            Type::Point => {
                let p = self.o.p3bd()?;
                e.fs(&[(10, p[0]), (20, p[1])]);
                if p[2] != 0.0 {
                    e.f(30, p[2]);
                }
            }
            Type::Text | Type::Attrib | Type::Attdef => self.text(e)?,
            Type::MText => self.mtext(e)?,
            Type::LwPolyline => self.lwpolyline(e)?,
            Type::Ole2Frame => {
                self.o.bs()?;
                if !r14 {
                    self.o.bs()?;
                }
                let n = self.o.bl()?;
                if (1..=64_000_000).contains(&n) {
                    e.ole = self.o.bytes(n as usize)?;
                }
            }
            Type::Polyline2d => {
                e.flags = self.o.bs()?;
                self.o.bs()?;
                self.o.bd()?;
                self.o.bd()?;
                self.thickness()?;
                e.elevation = self.o.bd()?;
                e.normal = self.extrusion()?;
                self.vertex_range(e)?;
            }
            Type::Polyline3d => {
                self.o.rc()?;
                e.flags = (self.o.rc()? & 1) as i32;
                self.vertex_range(e)?;
            }
            Type::PolylinePface => {
                e.i(71, self.o.bs()?);
                e.i(72, self.o.bs()?);
                self.vertex_range(e)?;
            }
            Type::PolylineMesh => {
                e.flags = self.o.bs()?;
                self.o.bs()?;
                e.i(71, self.o.bs()?);
                e.i(72, self.o.bs()?);
                self.o.bs()?;
                self.o.bs()?;
                self.vertex_range(e)?;
            }
            Type::Vertex2d => {
                e.vflags = self.o.rc()? as i32;
                let p = self.o.p3bd()?;
                // eksi genişlik: başlangıç ve bitiş aynı, ikincisi yazılmaz
                if self.o.bd()? >= 0.0 {
                    self.o.bd()?;
                }
                e.v = [p[0], p[1], 0.0, self.o.bd()?];
            }
            Type::Vertex3d | Type::VertexPface | Type::VertexMesh => {
                e.vflags = self.o.rc()? as i32;
                let p = self.o.p3bd()?;
                e.v = [p[0], p[1], p[2], 0.0];
            }
            Type::VertexPfaceFace => {
                e.vflags = 128;
                for k in 71..75 {
                    e.i(k, self.o.bs()?); // köşe sıra no'su 1'den; eksi: görünmez kenar
                }
            }
            Type::Insert | Type::MInsert => self.insert(e)?,
            Type::Dimension => {
                self.hs.handle(0)?; // ölçü stili
                e.block = self.hs.handle(0)?;
            }
            Type::Face3d => {
                let o = &mut self.o;
                let mut p = [[0.0; 3]; 4];
                if r14 {
                    for q in &mut p {
                        *q = o.p3bd()?;
                    }
                    o.bs()?;
                } else {
                    let (no_flags, flat) = (o.bit()?, o.bit()?);
                    p[0] = [o.rd()?, o.rd()?, if flat { 0.0 } else { o.rd()? }];
                    for k in 1..4 {
                        let q = p[k - 1];
                        p[k] = [o.dd(q[0])?, o.dd(q[1])?, o.dd(q[2])?];
                    }
                    if !no_flags {
                        o.bs()?;
                    }
                }
                for (k, p) in p.iter().enumerate() {
                    let k = k as i32;
                    e.fs(&[(10 + k, p[0]), (20 + k, p[1]), (30 + k, p[2])]);
                }
            }
            Type::Solid | Type::Trace => {
                self.thickness()?;
                let z = self.o.bd()?;
                let mut p = [[0.0; 2]; 4];
                for q in &mut p {
                    *q = self.o.p2rd()?;
                }
                let n = self.extrusion()?;
                for (k, p) in p.iter().enumerate() {
                    e.fs(&[(10 + k as i32, p[0]), (20 + k as i32, p[1])]);
                }
                e.normal(n, 0.0, 30);
                if n[0].abs() <= 1e-9 && n[1].abs() <= 1e-9 {
                    e.flat_z = if n[2] < 0.0 { -z } else { z };
                }
            }
            Type::Ellipse => {
                let o = &mut self.o;
                let (c, major) = (o.p3bd()?, o.p3bd()?);
                o.p3bd()?;
                e.flat_z = c[2];
                e.fs(&[(10, c[0]), (20, c[1]), (11, major[0]), (21, major[1]), (40, o.bd()?), (41, o.bd()?), (42, o.bd()?)]);
            }
            Type::Spline => self.spline(e)?,
            Type::Ray | Type::XLine => {
                let (p, d) = (self.o.p3bd()?, self.o.p3bd()?);
                e.fs(&[(10, p[0]), (20, p[1]), (30, p[2]), (11, d[0]), (21, d[1]), (31, d[2])]);
            }
            Type::Hatch => self.hatch(e)?,
            Type::Leader => {
                let o = &mut self.o;
                o.bit()?;
                o.bs()?;
                o.bs()?;
                for _ in 0..count(o.bl()?, 100_000)? {
                    let p = o.p3bd()?;
                    e.fs(&[(10, p[0]), (20, p[1])]);
                }
            }
            Type::Block => e.name = self.tv()?,
            Type::End
            | Type::Dictionary
            | Type::BlockHeader
            | Type::Layer
            | Type::Style
            | Type::Linetype
            | Type::AppId
            | Type::SpatialFilter
            | Type::Unread => {}
        }
        Ok(())
    }

    fn vertex_range(&mut self, e: &mut Ent) -> Res<()> {
        if self.since(Version::R2004) {
            let n = count(self.o.bl()?, 10_000_000)?;
            e.owned = Some((0..n).map(|_| self.hs.handle(0)).collect::<Res<_>>()?);
            return Ok(());
        }
        e.vertices = [self.hs.handle(0)?, self.hs.handle(0)?];
        Ok(())
    }

    fn text(&mut self, e: &mut Ent) -> Res<()> {
        let (mut elevation, mut align, mut oblique, mut rot, mut width) = (0.0, None, 0.0, 0.0, 1.0);
        let (mut h_align, mut v_align) = (0, 0);
        let (ins, normal, height, text);
        if self.r14() {
            elevation = self.o.bd()?;
            ins = self.o.p2rd()?;
            align = Some(self.o.p2rd()?);
            normal = self.o.p3bd()?;
            self.o.bd()?;
            oblique = self.o.bd()?;
            rot = self.o.bd()?;
            height = self.o.bd()?;
            width = self.o.bd()?;
            text = self.tv()?;
            self.o.bs()?;
            h_align = self.o.bs()?;
            v_align = self.o.bs()?;
        } else {
            // bayrak biti 1 ise alan yazılmamıştır
            let absent = self.o.rc()?;
            if absent & 1 == 0 {
                elevation = self.o.rd()?;
            }
            ins = self.o.p2rd()?;
            if absent & 2 == 0 {
                align = Some([self.o.dd(ins[0])?, self.o.dd(ins[1])?]);
            }
            normal = self.extrusion()?;
            self.thickness()?;
            if absent & 4 == 0 {
                oblique = self.o.rd()?;
            }
            if absent & 8 == 0 {
                rot = self.o.rd()?;
            }
            height = self.o.rd()?;
            if absent & 0x10 == 0 {
                width = self.o.rd()?;
            }
            text = self.tv()?;
            if absent & 0x20 == 0 {
                self.o.bs()?;
            }
            if absent & 0x40 == 0 {
                h_align = self.o.bs()?;
            }
            if absent & 0x80 == 0 {
                v_align = self.o.bs()?;
            }
        }
        if self.kind != Type::Text {
            if self.since(Version::R2010) {
                self.o.rc()?;
            }
            // çok satırlı öznitelikte araya MTEXT girer; bayraklar okunmaz (hakemle aynı)
            let multiline = self.since(Version::R2018) && self.o.rc()? > 1;
            if !multiline {
                e.name = self.tv()?; // etiket
                self.o.bs()?;
                e.flags = self.o.rc()? as i32; // 1: görünmez
                if self.kind == Type::Attdef {
                    e.prompt = self.prompt().unwrap_or_default();
                }
            }
        }
        e.fs(&[(10, ins[0]), (20, ins[1])]);
        if let Some(a) = align.filter(|_| h_align != 0 || v_align != 0) {
            e.fs(&[(11, a[0]), (21, a[1])]);
        }
        e.fs(&[(40, height), (50, to_degrees(rot))]);
        e.i(72, h_align);
        e.i(73, v_align);
        if width > 0.01 && (width - 1.0).abs() > 1e-6 {
            e.f(41, width);
        }
        if oblique.abs() > 1e-6 {
            e.f(51, to_degrees(oblique));
        }
        e.normal(normal, elevation, 30);
        e.codes.push((1, V::S(text)));
        e.style = self.hs.handle(0).unwrap_or(0);
        Ok(())
    }

    /// Öznitelik tanımının sorusu.
    fn prompt(&mut self) -> Res<String> {
        if self.since(Version::R2007) {
            self.o.bit()?; // yeri kilitli
        }
        if self.since(Version::R2010) {
            self.o.rc()?;
        }
        self.tv()
    }

    fn mtext(&mut self, e: &mut Ent) -> Res<()> {
        let unicode = self.version.unicode();
        let o = &mut self.o;
        let ins = o.p3bd()?;
        o.p3bd()?;
        let dir = o.p3bd()?;
        let width = o.bd()?;
        if unicode {
            o.bd()?; // çerçeve yüksekliği
        }
        let height = o.bd()?;
        let attach = o.bs()?;
        o.bs()?;
        o.bd()?;
        o.bd()?;
        let text = self.tv()?;
        let mut spacing = 1.0;
        if !self.r14() {
            self.o.bs()?;
            spacing = self.o.bd()?;
            self.o.bit()?;
        }
        if width > 0.0 {
            e.f(41, width);
        }
        if spacing > 0.05 && spacing < 20.0 {
            e.f(44, spacing);
        }
        e.fs(&[(10, ins[0]), (20, ins[1]), (11, dir[0]), (21, dir[1]), (40, height)]);
        e.flat_z = ins[2];
        e.i(71, attach);
        e.codes.push((1, V::S(text.replace("\r\n", "\\P").replace('\n', "\\P"))));
        e.style = self.hs.handle(0).unwrap_or(0);
        Ok(())
    }

    fn lwpolyline(&mut self, e: &mut Ent) -> Res<()> {
        let r14 = self.r14();
        let o = &mut self.o;
        let f = o.bs()?;
        let mut width = if f & 4 != 0 { o.bd()? } else { 0.0 };
        if f & 8 != 0 {
            e.elevation = o.bd()?;
        }
        if f & 2 != 0 {
            o.bd()?;
        }
        if f & 1 != 0 {
            e.normal = o.p3bd()?;
        }
        let n = o.bl()?;
        let n_bulge = if f & 0x10 != 0 { o.bl()? } else { 0 };
        let n_id = if f & 0x400 != 0 { o.bl()? } else { 0 };
        let n_width = if f & 0x20 != 0 { o.bl()? } else { 0 };
        let mut pts: Vec<[f64; 3]> = vec![];
        for _ in 0..count(n, 5_000_000)? {
            let [x, y] = match pts.last() {
                Some(&[x, y, _]) if !r14 => [o.dd(x)?, o.dd(y)?],
                _ => o.p2rd()?,
            };
            pts.push([x, y, 0.0]);
        }
        for k in 0..n_bulge.max(0) as usize {
            let b = o.bd()?;
            if let Some(p) = pts.get_mut(k) {
                p[2] = b;
            }
        }
        for _ in 0..n_id {
            o.bl()?;
        }
        // köşe genişliklerinin hepsi aynıysa sabit genişlik (çerçeveler, kalın sınırlar)
        let (mut first, mut same) = (f64::NAN, true);
        let mut widths = vec![];
        for _ in 0..n_width {
            let (a, b) = (o.bd()?, o.bd()?);
            widths.extend([a, b]);
            if first.is_nan() {
                first = a;
            }
            same &= !((a - first).abs() > 1e-9 || (b - first).abs() > 1e-9);
        }
        if n_width > 0 && same && width == 0.0 {
            width = first;
        } else if width == 0.0 && widths.iter().any(|w| *w > 0.0) {
            e.more = widths.into_iter().map(|w| (extra::WIDTH, w)).collect();
        }
        e.i(70, (f & 0x200 != 0) as i32);
        if width > 0.0 {
            e.f(43, width);
        }
        for [x, y, b] in pts {
            e.fs(&[(10, x), (20, y)]);
            if b != 0.0 {
                e.f(42, b);
            }
        }
        e.normal(e.normal, e.elevation, 38);
        Ok(())
    }

    fn insert(&mut self, e: &mut Ent) -> Res<()> {
        let (r14, r2004) = (self.r14(), self.since(Version::R2004));
        let o = &mut self.o;
        let p = o.p3bd()?;
        let (mut sx, mut sy) = (1.0, 1.0);
        if r14 {
            [sx, sy, _] = o.p3bd()?;
        } else {
            match o.bb()? {
                0 => {
                    sx = o.rd()?;
                    sy = o.dd(sx)?;
                    o.dd(sx)?;
                }
                1 => {
                    sy = o.dd(1.0)?;
                    o.dd(1.0)?;
                }
                2 => {
                    sx = o.rd()?;
                    sy = sx;
                }
                _ => {}
            }
        }
        let (rot, n) = (o.bd()?, o.p3bd()?);
        if o.bit()? && r2004 {
            o.bl()?; // öznitelik sayısı
        }
        e.fs(&[(10, p[0]), (20, p[1]), (41, sx), (42, sy), (50, to_degrees(rot))]);
        if self.kind == Type::MInsert {
            e.i(70, o.bs()?);
            e.i(71, o.bs()?);
            e.f(44, o.bd()?);
            e.f(45, o.bd()?);
        }
        e.normal(n, p[2], 30);
        e.block = self.hs.handle(0)?;
        Ok(())
    }

    fn spline(&mut self, e: &mut Ent) -> Res<()> {
        let r2013 = self.since(Version::R2013);
        let o = &mut self.o;
        let mut scenario = o.bl()?;
        let mut closed_flag = false;
        if r2013 {
            let (flags, parametrization) = (o.bl()?, o.bl()?);
            closed_flag = flags & 4 != 0;
            scenario = if parametrization == 15 || flags & 8 == 0 { 1 } else { 2 };
        }
        e.more.push((extra::DEGREE, o.bl()? as f64));
        let (mut knots, mut control, mut fit, mut weights, mut closed) = (0, 0, 0, false, false);
        if scenario == 2 {
            o.bd()?;
            o.p3bd()?;
            o.p3bd()?;
            fit = o.bl()?;
        } else {
            o.bit()?;
            closed = o.bit()?;
            o.bit()?;
            o.bd()?;
            o.bd()?;
            knots = o.bl()?;
            control = o.bl()?;
            weights = o.bit()?;
        }
        for _ in 0..knots {
            e.more.push((extra::KNOT, o.bd()?));
        }
        e.i(70, (closed || closed_flag) as i32);
        for _ in 0..control {
            let p = o.p3bd()?;
            e.more.push((extra::CONTROL_Z, p[2]));
            if weights {
                e.more.push((extra::WEIGHT, o.bd()?));
            }
            e.fs(&[(10, p[0]), (20, p[1])]);
        }
        for _ in 0..fit {
            let p = o.p3bd()?;
            e.more.push((extra::FIT_Z, p[2]));
            e.fs(&[(11, p[0]), (21, p[1])]);
        }
        Ok(())
    }

    fn hatch(&mut self, e: &mut Ent) -> Res<()> {
        let gradient = if self.since(Version::R2004) { self.gradient()? } else { None };
        self.o.bd()?;
        self.o.p3bd()?;
        let mut h = HatchData { name: self.tv()?, solid: self.o.bit()?, kind: 1, gradient, scale: 1.0, ..Default::default() };
        self.o.bit()?;
        for _ in 0..self.o.bl()? {
            let p = self.hatch_path()?;
            for _ in 0..self.o.bl()? {
                self.hs.handle(0)?;
            }
            if p.pts.len() >= 2 {
                h.paths.push(p);
            }
        }
        // desen bozuksa sınırlar yine geçerlidir (çizgileri eksik desen hiç yazılmaz)
        let _ = hatch_pattern(&mut self.o, &mut h);
        e.hatch = Some(Box::new(h));
        Ok(())
    }

    /// Gradyan dolgunun ilk rengi.
    fn gradient(&mut self) -> Res<Option<i32>> {
        let on = self.o.bl()? != 0;
        self.o.bl()?;
        self.o.bd()?;
        self.o.bd()?;
        self.o.bl()?;
        self.o.bd()?;
        let mut first = None;
        for _ in 0..self.o.bl()? {
            self.o.bd()?;
            let c = self.cm_color()?;
            first.get_or_insert(c);
        }
        self.tv()?;
        Ok(first.filter(|_| on).map(|(index, rgb)| rgb.unwrap_or(aci(index) & 0xFF_FFFF)))
    }

    fn hatch_path(&mut self) -> Res<Path> {
        let r2010 = self.since(Version::R2010);
        let o = &mut self.o;
        let flags = o.bl()?;
        let (mut pts, mut closed) = (vec![], true);
        if flags & 2 != 0 {
            let bulges = o.bit()?;
            closed = o.bit()?;
            for _ in 0..o.bl()? {
                let p = o.p2rd()?;
                pts.push([p[0], p[1], if bulges { o.bd()? } else { 0.0 }]);
            }
            return Ok(Path { pts, closed, flags });
        }
        for _ in 0..o.bl()? {
            match o.rc()? {
                1 => {
                    let (a, b) = (o.p2rd()?, o.p2rd()?);
                    add_point(&mut pts, a);
                    add_point(&mut pts, b);
                }
                2 => {
                    let (c, r) = (o.p2rd()?, o.bd()?);
                    arc_edge(&mut pts, c, [r, r], 0.0, [o.bd()?, o.bd()?], o.bit()?)?;
                }
                3 => {
                    let (c, m, ratio) = (o.p2rd()?, o.p2rd()?, o.bd()?);
                    let r = hypot(m[0], m[1]);
                    arc_edge(&mut pts, c, [r, r * ratio], atan2(m[1], m[0]), [o.bd()?, o.bd()?], o.bit()?)?;
                }
                4 => {
                    o.bl()?;
                    let rational = o.bit()?;
                    o.bit()?;
                    let (knots, control) = (o.bl()?, o.bl()?);
                    for _ in 0..knots {
                        o.bd()?;
                    }
                    for _ in 0..control {
                        let p = o.p2rd()?;
                        if rational {
                            o.bd()?;
                        }
                        add_point(&mut pts, p);
                    }
                    if r2010 {
                        let fit = o.bl()?;
                        if fit > 0 {
                            for _ in 0..fit as i64 + 2 {
                                o.p2rd()?; // geçiş noktaları, uç teğetleri
                            }
                        }
                    }
                }
                _ => return Err(Bad("tarama kenarı")),
            }
        }
        Ok(Path { pts, closed, flags })
    }
}

/// Stil, tür; düz dolgu değilse açı, ölçek ve (ölçeklenmiş, döndürülmüş) desen çizgileri.
fn hatch_pattern(o: &mut Bits, h: &mut HatchData) -> Res<()> {
    h.style = o.bs()?;
    h.kind = o.bs()?;
    if h.solid {
        return Ok(());
    }
    h.angle = o.bd()?;
    h.scale = o.bd()?;
    o.bit()?;
    let n = o.bs()?;
    if !(1..=64).contains(&n) {
        return Ok(());
    }
    let mut lines = vec![];
    for _ in 0..n {
        let mut l = (0..5).map(|_| o.bd()).collect::<Res<Vec<_>>>()?;
        for _ in 0..count(o.bs()?, 64)? {
            l.push(o.bd()?);
        }
        lines.push(l);
    }
    h.lines = Some(lines);
    Ok(())
}

/// Bir öncekiyle çakışan nokta eklenmez.
fn add_point(pts: &mut Vec<[f64; 3]>, p: [f64; 2]) {
    if !pts.last().is_some_and(|l| (l[0] - p[0]).abs() < 1e-9 && (l[1] - p[1]).abs() < 1e-9) {
        pts.push([p[0], p[1], 0.0]);
    }
}

/// Yay ya da elips yayı kenarı; tam tur 72 parça.
fn arc_edge(pts: &mut Vec<[f64; 3]>, c: [f64; 2], r: [f64; 2], rot: f64, [s, e]: [f64; 2], ccw: bool) -> Res<()> {
    let (a0, mut a1) = if ccw { (s, e) } else { (-s, -e) };
    if (a1 - a0).is_nan() || (a1 - a0).abs() > 1e6 {
        return Err(Bad("yay açısı"));
    }
    if ccw {
        while a1 <= a0 {
            a1 += 2.0 * PI;
        }
    } else {
        while a1 >= a0 {
            a1 -= 2.0 * PI;
        }
    }
    let steps = (((a1 - a0).abs() / (2.0 * PI) * 72.0).ceil() as i32).max(4);
    let (cr, sr) = (cos(rot), sin(rot));
    for i in 0..=steps {
        let a = a0 + (a1 - a0) * i as f64 / steps as f64;
        let (x, y) = (r[0] * cos(a), r[1] * sin(a));
        add_point(pts, [c[0] + x * cr - y * sr, c[1] + x * sr + y * cr]);
    }
    Ok(())
}

impl Ent {
    fn f(&mut self, code: i32, v: f64) {
        self.codes.push((code, V::F(v)));
    }
    fn fs(&mut self, v: &[(i32, f64)]) {
        self.codes.extend(v.iter().map(|(c, v)| (*c, V::F(*v))));
    }
    fn i(&mut self, code: i32, v: i32) {
        self.codes.push((code, V::I(v)));
    }
    /// Eğik normal kotla birlikte, tam ters normal yalnız 230 ile yazılır.
    fn normal(&mut self, n: [f64; 3], z: f64, z_code: i32) {
        if n[0].abs() > 1e-9 || n[1].abs() > 1e-9 {
            self.fs(&[(210, n[0]), (220, n[1]), (230, n[2])]);
            if z != 0.0 {
                self.f(z_code, z);
            }
            return;
        }
        if n[2] < 0.0 {
            self.f(230, n[2]);
        }
        self.flat_z = if n[2] < 0.0 { -z } else { z };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_edges_go_the_right_way() {
        let run = |s, e, ccw| {
            let mut p = vec![];
            arc_edge(&mut p, [10.0, 0.0], [2.0, 1.0], PI / 2.0, [s, e], ccw).unwrap();
            p
        };
        // büyük eksen y yönünde: a = 0 → (10, 2); a = 90° → (9, 0)
        let p = run(0.0, PI / 2.0, true);
        assert_eq!(p.len(), 19);
        assert!((p[0][1] - 2.0).abs() < 1e-12 && (p[18][0] - 9.0).abs() < 1e-12);
        // saat yönü kenarda açılar aynalıdır
        let p = run(0.0, PI / 2.0, false);
        assert!((p[18][0] - 11.0).abs() < 1e-12);
        assert_eq!(run(0.0, 0.0, true).len(), 73);
        assert!(arc_edge(&mut vec![], [0.0; 2], [1.0; 2], 0.0, [f64::INFINITY, 0.0], true).is_err());
    }

    #[test]
    fn lineweight_indices() {
        assert_eq!([0, 7, 23, 24, 29, 30, 31, 255].map(lineweight), [0, 25, 211, -1, -1, -2, -3, -1]);
    }
}
