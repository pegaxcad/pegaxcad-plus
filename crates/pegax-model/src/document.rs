use crate::hatch::Hatch;
use pegax_geom::Nurbs;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// Adlar tablosundaki sıra ([`Document::name`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NameId(pub u32);

impl NameId {
    pub const NONE: NameId = NameId(u32::MAX);
}

/// Katmanın kaydedilen durumu. Ekrandakinden iki yerde ayrılır (hakemde görüntüleyici ve düzenleyici de böyledir):
/// DWG'deki kalınlık ekranda kullanılmaz ama korunur; katman tabloda iki kez geçiyorsa ekran ilkini, kayıt sonuncusunu alır.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerState {
    /// ARGB
    pub color: i32,
    pub visible: bool,
    pub lineweight: i32,
}

impl Default for LayerState {
    fn default() -> Self {
        LayerState { color: crate::color::WHITE, visible: true, lineweight: -3 }
    }
}

/// Katmanın hakemin bilmediği özellikleri.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LayerMore {
    /// donuk: nesneleri çizime, yakalamaya ve hesaplara girmez, dosyada kalır
    pub frozen: bool,
    /// donukluğu bir yana, katman kapalı (kaydederken ikisi ayrı yazılır)
    pub off: bool,
    /// silinmiş: listelerde, dosyada ve projede yoktur; sıralar değişmesin diye tabloda kalır
    pub gone: bool,
    /// kâğıda basılmaz
    pub no_plot: bool,
    /// yüzde; 0 dolu, 90 en çok
    pub transparency: u8,
    pub description: String,
}

/// Katman tablosu kaydı.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    /// ARGB
    pub color: i32,
    pub visible: bool,
    /// 1/100 mm; −3 varsayılan
    pub lineweight: i32,
    /// kaydederken yazılan değerler
    pub saved: LayerState,
    /// çizgi tipi adı (dosyadaki yazımıyla)
    pub linetype: Option<String>,
    /// kilitli katmanın nesneleri değiştirilemez
    pub locked: bool,
    pub more: LayerMore,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LineTypeElement {
    /// + çizgi, − boşluk, 0 nokta
    pub len: f64,
    /// DXF 74: 1 mutlak açı, 2 yazı, 4 şekil
    pub flags: i32,
    pub scale: f64,
    pub rot: f64,
    pub dx: f64,
    pub dy: f64,
    pub text: Option<String>,
}

/// Ekranda kesik çizilen çizgi tipi; ad büyük harf.
#[derive(Clone, Debug, PartialEq)]
pub struct LineType {
    pub name: String,
    pub total: f64,
    pub elements: Vec<LineTypeElement>,
}

/// LTYPE tablosu kaydı, dosyadaki haliyle (kaydetmek için). Çizilmeyen tipler de burada durur.
#[derive(Clone, Debug, PartialEq)]
pub struct LineTypeRecord {
    pub name: String,
    pub description: String,
    pub total: f64,
    pub dashes: Vec<f64>,
    /// yazılı tipte öğelerin kendisi (hakem yazıyı kaydetmez); yazısızda boş
    pub elements: Vec<LineTypeElement>,
}

/// Yazı stili (STYLE tablosu).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TextStyle {
    pub name: String,
    pub font: String,
    pub big_font: String,
    pub height: f64,
    pub width: f64,
    /// derece
    pub oblique: f64,
    /// DXF 70: 1 şekil dosyası, 4 düşey
    pub flags: i32,
    /// DXF 71: 2 ters, 4 baş aşağı
    pub generation: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    /// büyük harf ad (anahtar)
    pub name: String,
    pub base: [f64; 2],
    /// [`Document::block_entities`] içindeki aralık
    pub entities: Range<u32>,
    /// dinamik blok: görünümü okunur, parametreleri okunmaz
    pub dynamic: bool,
    /// silinmiş ya da geri alınmış tanım; sıralar değişmesin diye tabloda kalır
    pub gone: bool,
}
impl Block {
    pub fn new(name: String, base: [f64; 2], entities: Range<u32>) -> Block {
        Block { name, base, entities, dynamic: false, gone: false }
    }
}

/// Nesne türü. Yorumlar [`EntRef::f`] / [`EntRef::ints`] / [`EntRef::str`] düzenidir.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[repr(u8)]
pub enum Kind {
    /// Tanınmayan tür; s0 = DXF adı. Kaybolmaz, çizilmez.
    Other,
    /// f: x1,y1,z1,x2,y2,z2
    Line,
    /// f: kot, (x,y,bulge)…; i: bayrak
    LwPolyline,
    /// f: (x,y,z,bulge)…; i: bayrak, M, N, köşe bayrakları…, (bayrak&64 ise) köşe başına 4 yüz indisi
    Polyline,
    /// f: x,y,z,r
    Circle,
    /// f: x,y,z,r,başlangıç°,bitiş°
    Arc,
    /// f: x,y,z (kot yoksa NaN); s: ad, kod
    Point,
    /// f: 4×(x,y,z); i: kenar bayrağı
    Face3d,
    /// f: 4×(x,y,z), köşe sırası 1-2-4-3
    Solid,
    Trace,
    /// f: x,y,z,yükseklik,açı°,genişlik çarpanı,eğim°,x2,y2; i: yatay, düşey, 2. nokta var, stil, DXF 73; s: yazı.
    /// Bloğa bağlı öznitelikte i'nin altıncısı bayraktır ([`ATTRIB_HIDDEN`])
    Text,
    Attrib,
    /// f: x,y,z,yükseklik,açı°,sarma genişliği,satır aralığı,yön x,yön y, varsa sütun sayısı ve arası; i: bağlantı 1–9, yön var, stil; s: ham yazı
    MText,
    /// f: x,y,z,sx,sy,sz,açı°,sütun aralığı,satır aralığı; i: sütun, satır; s: blok adı
    Insert,
    /// s: blok adı
    Dimension,
    /// f: merkez xyz, büyük eksen xyz, oran, t0, t1
    Ellipse,
    /// f: kontrol x,y…, geçiş x,y…, kontrol z…, geçiş z…, düğümler…, ağırlıklar…; i: bayrak, ilk üç dizinin uzunluğu (değer),
    /// derece (0: eğri değil, noktaların kırığı), düğüm ve ağırlık sayısı. Bkz. [`EntRef::curve`]
    Spline,
    /// f: x,y…
    Leader,
    /// f: x1,y1,x2,y2
    Ole2Frame,
    /// f: kot; [`EntRef::hatch`]
    Hatch,
    /// yardımcı çizgi; f: x,y,z ve doğrultu xyz; i: iki yöne de sonsuz (XLINE), yoksa ışın (RAY). Paftaya basılmaz.
    Ray,
    /// Öznitelik tanımı. f ve i [`Kind::Text`] gibi, i'nin altıncısı bayrak; s: varsayılan değer, etiket, soru. Çizilmez.
    Attdef,
}

/// Öznitelik görünmez.
pub const ATTRIB_HIDDEN: i32 = 1;

impl Kind {
    pub fn from_dxf(s: &str) -> Kind {
        use Kind::*;
        match s {
            "LINE" => Line,
            "LWPOLYLINE" => LwPolyline,
            "POLYLINE" => Polyline,
            "CIRCLE" => Circle,
            "ARC" => Arc,
            "POINT" => Point,
            "3DFACE" => Face3d,
            "SOLID" => Solid,
            "TRACE" => Trace,
            "TEXT" => Text,
            "ATTRIB" => Attrib,
            "MTEXT" => MText,
            "INSERT" => Insert,
            "DIMENSION" => Dimension,
            "ELLIPSE" => Ellipse,
            "SPLINE" => Spline,
            "LEADER" => Leader,
            "OLE2FRAME" => Ole2Frame,
            "HATCH" => Hatch,
            "XLINE" | "RAY" => Ray,
            "ATTDEF" => Attdef,
            _ => Other,
        }
    }

    fn dxf_name(self) -> &'static str {
        use Kind::*;
        match self {
            Other => "",
            Line => "LINE",
            LwPolyline => "LWPOLYLINE",
            Polyline => "POLYLINE",
            Circle => "CIRCLE",
            Arc => "ARC",
            Point => "POINT",
            Face3d => "3DFACE",
            Solid => "SOLID",
            Trace => "TRACE",
            Text => "TEXT",
            Attrib => "ATTRIB",
            MText => "MTEXT",
            Insert => "INSERT",
            Dimension => "DIMENSION",
            Ellipse => "ELLIPSE",
            Spline => "SPLINE",
            Leader => "LEADER",
            Ole2Frame => "OLE2FRAME",
            Hatch => "HATCH",
            Ray => "RAY",
            Attdef => "ATTDEF",
        }
    }
}

pub const FLAG_PAPER: u8 = 1;
pub const FLAG_HIDDEN: u8 = 2;
/// Yalnız görüntü için türetilmiş nesne (DWG taramasının sınır çizgisi); kaydedilmez.
pub const FLAG_DERIVED: u8 = 4;
/// Düzenlemede silindi: çizilmez, seçilmez, kaydedilmez. Sırası yerinde kalır ki geri alma ve ekran eşlemesi bozulmasın.
pub const FLAG_DELETED: u8 = 8;
/// Kilitli nesne: değiştirilmez. Yalnız proje dosyasında saklanır.
pub const FLAG_LOCKED: u8 = 16;
/// katmanı donuk; yalnız düzenleyici koyar
pub const FLAG_FROZEN: u8 = 32;
/// [`EntityTable::set_transparency`]: bloktan
pub const BY_BLOCK: i8 = -1;
/// Kullanıcı alanı: ad, değer.
pub type Datum = (String, String);

/// Bütün nesnelerin ortak özellikleri.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Common {
    /// katman adı (dosyadaki yazımıyla); kayıtta katman yoksa [`NameId::NONE`] ("0" sayılır)
    pub layer: NameId,
    /// ACI: 0 bloktan, 256 katmandan, eksi: çizilmez
    pub color: i32,
    /// 0xRRGGBB
    pub true_color: Option<u32>,
    /// 1/100 mm; −1 katmandan, −2 bloktan
    pub lineweight: Option<i32>,
    /// çizgi tipi adı (dosyadaki yazımıyla)
    pub linetype: NameId,
    pub linetype_scale: f64,
    pub flags: u8,
    /// dışa doğru normal (DXF 210) ve OCS kotu
    pub normal: [f64; 3],
    pub elevation: f64,
}
impl Common {
    /// Katmanın renginde ve kalınlığında, düz (OCS'siz) nesne.
    pub fn on(layer: NameId) -> Common {
        Common {
            layer,
            color: 256,
            true_color: None,
            lineweight: None,
            linetype: NameId::NONE,
            linetype_scale: 1.0,
            flags: 0,
            normal: [0.0, 0.0, 1.0],
            elevation: 0.0,
        }
    }
}

const NO_LW: i32 = i32::MIN;
const NO_COLOR: u32 = u32::MAX;
const NO_STR: u32 = u32::MAX;

/// Nesneler, sütun düzeninde (SoA). Sık alanlar sıkı dizilerde, nadir alanlar (normal, kırpma, tarama…) seyrek tablolarda.
#[derive(Clone, Debug)]
pub struct EntityTable {
    pub(crate) kind: Vec<Kind>,
    pub(crate) flags: Vec<u8>,
    pub(crate) layer: Vec<NameId>,
    pub(crate) color: Vec<i32>,
    pub(crate) true_color: Vec<u32>,
    pub(crate) lineweight: Vec<i32>,
    pub(crate) linetype: Vec<NameId>,
    pub(crate) source: Vec<u32>,
    // havuz sınırları: n+1 değer
    pub(crate) f_at: Vec<u32>,
    pub(crate) i_at: Vec<u32>,
    pub(crate) s_at: Vec<u32>,
    pub(crate) f: Vec<f64>,
    pub(crate) i: Vec<i32>,
    /// `text` içindeki (başlangıç, uzunluk); uzunluk NO_STR = değer yok
    pub(crate) s: Vec<(u32, u32)>,
    pub(crate) text: String,
    pub(crate) linetype_scale: HashMap<u32, f64>,
    pub(crate) normal: HashMap<u32, ([f64; 3], f64)>,
    pub(crate) clip: HashMap<u32, Box<[f64]>>,
    pub(crate) hatch: HashMap<u32, Box<Hatch>>,
    pub(crate) outline: HashMap<u32, Box<[f64]>>,
    pub(crate) width: HashMap<u32, f64>,
    pub(crate) widths: HashMap<u32, Box<[f64]>>,
    pub(crate) tag: HashMap<u32, NameId>,
    pub(crate) elevation: HashMap<u32, f64>,
    pub(crate) order: HashMap<u32, i32>,
    pub(crate) transparency: HashMap<u32, i8>,
    pub(crate) data: HashMap<u32, Box<[Datum]>>,
}

impl Default for EntityTable {
    fn default() -> Self {
        EntityTable {
            kind: vec![],
            flags: vec![],
            layer: vec![],
            color: vec![],
            true_color: vec![],
            lineweight: vec![],
            linetype: vec![],
            source: vec![],
            f_at: vec![0],
            i_at: vec![0],
            s_at: vec![0],
            f: vec![],
            i: vec![],
            s: vec![],
            text: String::new(),
            linetype_scale: HashMap::new(),
            normal: HashMap::new(),
            clip: HashMap::new(),
            hatch: HashMap::new(),
            outline: HashMap::new(),
            width: HashMap::new(),
            widths: HashMap::new(),
            tag: HashMap::new(),
            elevation: HashMap::new(),
            order: HashMap::new(),
            transparency: HashMap::new(),
            data: HashMap::new(),
        }
    }
}

fn u(n: usize) -> u32 {
    u32::try_from(n).expect("nesne havuzu 2^32 sınırını aştı")
}

impl EntityTable {
    pub fn len(&self) -> usize {
        self.kind.len()
    }
    pub fn is_empty(&self) -> bool {
        self.kind.is_empty()
    }
    pub fn get(&self, i: usize) -> EntRef<'_> {
        assert!(i < self.len());
        EntRef { t: self, i }
    }
    pub fn iter(&self) -> impl Iterator<Item = EntRef<'_>> {
        (0..self.len()).map(|i| EntRef { t: self, i })
    }

    // --- Yazma: değerler havuzlara eklenir, `finish` nesneyi kapatır.

    pub fn push_f(&mut self, v: f64) {
        self.f.push(v);
    }
    pub fn push_fs(&mut self, v: &[f64]) {
        self.f.extend_from_slice(v);
    }
    pub fn push_i(&mut self, v: i32) {
        self.i.push(v);
    }
    pub fn push_str(&mut self, parts: Option<&[&str]>) {
        let at = u(self.text.len());
        let len = match parts {
            None => NO_STR,
            Some(p) => {
                p.iter().for_each(|x| self.text.push_str(x));
                u(self.text.len()) - at
            }
        };
        self.s.push((at, len));
    }
    /// Açık nesnenin (henüz kapanmamış) sayıları.
    pub fn open_f(&mut self) -> &mut [f64] {
        &mut self.f[*self.f_at.last().expect("dizi 0 ile başlar") as usize..]
    }
    /// Açık nesneyi kapatır; sırasını döndürür. `source`: dosyadaki kayıt sırası.
    pub fn finish(&mut self, kind: Kind, c: &Common, source: u32) -> u32 {
        let id = u(self.kind.len());
        self.kind.push(kind);
        self.flags.push(c.flags);
        self.layer.push(c.layer);
        self.color.push(c.color);
        self.true_color.push(c.true_color.unwrap_or(NO_COLOR));
        self.lineweight.push(c.lineweight.unwrap_or(NO_LW));
        self.linetype.push(c.linetype);
        self.source.push(source);
        self.f_at.push(u(self.f.len()));
        self.i_at.push(u(self.i.len()));
        self.s_at.push(u(self.s.len()));
        if c.linetype_scale != 1.0 {
            self.linetype_scale.insert(id, c.linetype_scale);
        }
        if c.normal != [0.0, 0.0, 1.0] {
            self.normal.insert(id, (c.normal, c.elevation));
        }
        id
    }
    pub fn set_deleted(&mut self, id: u32, deleted: bool) {
        let f = &mut self.flags[id as usize];
        *f = if deleted { *f | FLAG_DELETED } else { *f & !FLAG_DELETED };
    }
    pub fn set_hatch(&mut self, id: u32, h: Hatch) {
        self.hatch.insert(id, Box::new(h));
    }
    /// XCLIP sınırı (blok tanımı koordinatı, x,y…).
    pub fn set_clip(&mut self, id: u32, c: Vec<f64>) {
        self.clip.insert(id, c.into());
    }
    /// Taramanın ham sınır noktaları; [`Hatch::outline`] ile aynıysa verilmez.
    pub fn set_outline(&mut self, id: u32, p: Vec<f64>) {
        self.outline.insert(id, p.into());
    }
    /// Çoklu çizginin sabit genişliği.
    pub fn set_width(&mut self, id: u32, w: f64) {
        self.width.insert(id, w);
    }
    /// Çoklu çizginin köşeden çıkan her parçasının başındaki ve sonundaki genişlik.
    pub fn set_widths(&mut self, id: u32, w: Vec<f64>) {
        self.widths.insert(id, w.into());
    }
    /// `n`'den sonraki nesneler hiç eklenmemiş gibi olur.
    pub fn truncate(&mut self, n: usize) {
        if n >= self.len() {
            return;
        }
        let text = self.s[self.s_at[n] as usize..].iter().map(|s| s.0 as usize).min();
        self.f.truncate(self.f_at[n] as usize);
        self.i.truncate(self.i_at[n] as usize);
        self.s.truncate(self.s_at[n] as usize);
        text.into_iter().for_each(|t| self.text.truncate(t));
        for v in [&mut self.f_at, &mut self.i_at, &mut self.s_at] {
            v.truncate(n + 1);
        }
        self.kind.truncate(n);
        self.flags.truncate(n);
        self.layer.truncate(n);
        self.color.truncate(n);
        self.true_color.truncate(n);
        self.lineweight.truncate(n);
        self.linetype.truncate(n);
        self.source.truncate(n);
        let old = |k: &u32| (*k as usize) < n;
        self.linetype_scale.retain(|k, _| old(k));
        self.normal.retain(|k, _| old(k));
        self.clip.retain(|k, _| old(k));
        self.hatch.retain(|k, _| old(k));
        self.outline.retain(|k, _| old(k));
        self.width.retain(|k, _| old(k));
        self.widths.retain(|k, _| old(k));
        self.tag.retain(|k, _| old(k));
        self.elevation.retain(|k, _| old(k));
        self.order.retain(|k, _| old(k));
        self.transparency.retain(|k, _| old(k));
        self.data.retain(|k, _| old(k));
    }
    /// Yazıyı, kendisinden önceki blok yerleşiminin özniteliği yapar.
    pub fn set_tag(&mut self, id: u32, tag: NameId) {
        self.tag.insert(id, tag);
    }
    /// DWG'den okunan düzlemsel nesnenin dünya kotu ([`EntRef::f`] içinde yoktur: orası hakemin görüntü kaydıyla aynıdır).
    pub fn set_elevation(&mut self, id: u32, z: f64) {
        self.elevation.insert(id, z);
    }
    /// Çizim sırası düzeyi: büyük olan üstte çizilir; verilmeyen 0'dır.
    pub fn set_order(&mut self, id: u32, level: i32) {
        self.order.insert(id, level);
    }
    /// Yüzde saydam (0–90) ya da [`BY_BLOCK`]; verilmeyen katmandan alır.
    pub fn set_transparency(&mut self, id: u32, v: i8) {
        self.transparency.insert(id, v);
    }
    /// Saydamlığı ya da kullanıcı alanı olan nesne var mı?
    pub fn has_own(&self) -> bool {
        !self.transparency.is_empty() || !self.data.is_empty()
    }
    /// Kullanıcı alanları: ad, değer.
    pub fn set_data(&mut self, id: u32, v: Vec<Datum>) {
        self.data.insert(id, v.into());
    }
    /// `layer`'daki (adlar tablosunun sırasıyla) nesneler donar ya da çözülür; değişenleri verir.
    pub fn set_frozen(&mut self, layer: &[bool], frozen: bool) -> Vec<u32> {
        let mut out = vec![];
        for (i, l) in self.layer.iter().enumerate() {
            if layer.get(l.0 as usize).copied().unwrap_or(false) && (self.flags[i] & FLAG_FROZEN != 0) != frozen {
                self.flags[i] ^= FLAG_FROZEN;
                out.push(i as u32);
            }
        }
        out
    }
    pub fn set_frozen_one(&mut self, id: u32, frozen: bool) {
        let f = &mut self.flags[id as usize];
        *f = if frozen { *f | FLAG_FROZEN } else { *f & !FLAG_FROZEN };
    }
    /// Bütün nesneler 0 düzeyinde mi?
    pub fn is_flat(&self) -> bool {
        self.order.is_empty()
    }
}

/// Tablodaki bir nesneye bakış.
#[derive(Clone, Copy)]
pub struct EntRef<'a> {
    t: &'a EntityTable,
    i: usize,
}

impl<'a> EntRef<'a> {
    /// Nesnenin kimliği: tablodaki yeri.
    pub fn id(&self) -> u32 {
        self.i as u32
    }
    pub fn kind(&self) -> Kind {
        self.t.kind[self.i]
    }
    /// DXF tür adı.
    pub fn type_name(&self) -> &'a str {
        match self.kind() {
            Kind::Other => self.str(0).unwrap_or(""),
            Kind::Ray if self.ints()[0] != 0 => "XLINE",
            k => k.dxf_name(),
        }
    }
    pub fn layer(&self) -> NameId {
        self.t.layer[self.i]
    }
    pub fn color(&self) -> i32 {
        self.t.color[self.i]
    }
    pub fn true_color(&self) -> Option<u32> {
        Some(self.t.true_color[self.i]).filter(|c| *c != NO_COLOR)
    }
    pub fn lineweight(&self) -> Option<i32> {
        Some(self.t.lineweight[self.i]).filter(|c| *c != NO_LW)
    }
    pub fn linetype(&self) -> NameId {
        self.t.linetype[self.i]
    }
    pub fn linetype_scale(&self) -> f64 {
        self.t.linetype_scale.get(&(self.i as u32)).copied().unwrap_or(1.0)
    }
    pub fn is_paper(&self) -> bool {
        self.t.flags[self.i] & FLAG_PAPER != 0
    }
    /// Gizli, silinmiş ya da donuk: çizime ve hesaplara girmez.
    pub fn is_hidden(&self) -> bool {
        self.t.flags[self.i] & (FLAG_HIDDEN | FLAG_DELETED | FLAG_FROZEN) != 0
    }
    /// Gizli ya da silinmiş; donuk nesne yaşar.
    pub fn is_gone(&self) -> bool {
        self.t.flags[self.i] & (FLAG_HIDDEN | FLAG_DELETED) != 0
    }
    pub fn is_frozen(&self) -> bool {
        self.t.flags[self.i] & FLAG_FROZEN != 0
    }
    pub fn is_deleted(&self) -> bool {
        self.t.flags[self.i] & FLAG_DELETED != 0
    }
    pub fn is_locked(&self) -> bool {
        self.t.flags[self.i] & FLAG_LOCKED != 0
    }
    pub fn flags(&self) -> u8 {
        self.t.flags[self.i]
    }
    pub fn is_derived(&self) -> bool {
        self.t.flags[self.i] & FLAG_DERIVED != 0
    }
    /// Dosyadaki kayıt sırası (ENTITIES bölümünde; VERTEX/SEQEND dahil sayılır).
    pub fn source(&self) -> u32 {
        self.t.source[self.i]
    }
    /// Normal ve OCS kotu; (0,0,1) ise `None`.
    pub fn normal(&self) -> Option<([f64; 3], f64)> {
        self.t.normal.get(&(self.i as u32)).copied()
    }
    pub fn clip(&self) -> Option<&'a [f64]> {
        self.t.clip.get(&(self.i as u32)).map(|b| &**b)
    }
    pub fn hatch(&self) -> Option<&'a Hatch> {
        self.t.hatch.get(&(self.i as u32)).map(|b| &**b)
    }
    /// Taramanın ham sınır noktaları (x,y…; döngüler arasında NaN çifti): kenar uçları, yay merkezleri, kot ve tohum noktaları.
    pub fn outline(&self) -> Option<std::borrow::Cow<'a, [f64]>> {
        match self.t.outline.get(&(self.i as u32)) {
            Some(p) => Some((&**p).into()),
            None => self.hatch().map(|h| h.outline().into()),
        }
    }
    /// Çoklu çizginin sabit genişliği; yoksa 0.
    pub fn width(&self) -> f64 {
        self.t.width.get(&(self.i as u32)).copied().unwrap_or(0.0)
    }
    /// Köşe köşe değişen genişlik (parça başı, parça sonu); yoksa hepsi [`width`](Self::width).
    pub fn widths(&self) -> Option<&'a [f64]> {
        self.t.widths.get(&(self.i as u32)).map(|b| &**b)
    }
    /// SPLINE'ın eğrisi; düğümleri bilinmiyorsa ya da tutarsızsa yok.
    pub fn curve(&self) -> Option<Nurbs> {
        (self.kind() == Kind::Spline).then(|| curve(self.f(), self.ints())).flatten()
    }
    /// Öznitelik etiketi (yazı bir blok yerleşimine bağlıysa).
    pub fn tag(&self) -> Option<NameId> {
        self.t.tag.get(&(self.i as u32)).copied()
    }
    /// Bkz. [`EntityTable::set_elevation`].
    pub fn elevation(&self) -> Option<f64> {
        self.t.elevation.get(&(self.i as u32)).copied()
    }
    /// Bkz. [`EntityTable::set_order`].
    pub fn order(&self) -> i32 {
        self.t.order.get(&(self.i as u32)).copied().unwrap_or(0)
    }
    /// Bkz. [`EntityTable::set_transparency`].
    pub fn transparency(&self) -> Option<i8> {
        self.t.transparency.get(&(self.i as u32)).copied()
    }
    pub fn data(&self) -> &'a [Datum] {
        self.t.data.get(&(self.i as u32)).map_or(&[], |d| d)
    }
    /// Sayılar; düzen için bkz. [`Kind`].
    pub fn f(&self) -> &'a [f64] {
        &self.t.f[self.t.f_at[self.i] as usize..self.t.f_at[self.i + 1] as usize]
    }
    pub fn ints(&self) -> &'a [i32] {
        &self.t.i[self.t.i_at[self.i] as usize..self.t.i_at[self.i + 1] as usize]
    }
    pub(crate) fn has_str(&self, k: usize) -> bool {
        k < (self.t.s_at[self.i + 1] - self.t.s_at[self.i]) as usize
    }
    /// Türetilemeyen ham tarama sınırı.
    pub(crate) fn own_outline(&self) -> Option<&'a [f64]> {
        self.t.outline.get(&(self.i as u32)).map(|b| &**b)
    }
    pub fn str(&self, k: usize) -> Option<&'a str> {
        let r = &self.t.s[self.t.s_at[self.i] as usize..self.t.s_at[self.i + 1] as usize];
        let (at, len) = *r.get(k)?;
        (len != NO_STR).then(|| &self.t.text[at as usize..(at + len) as usize])
    }
}

/// SPLINE'ın sayılarından eğri; düzen [`Kind::Spline`]'dadır.
pub fn curve(f: &[f64], i: &[i32]) -> Option<Nurbs> {
    let [flag, nc, nf, nz, degree, tail] = *i else { return None };
    let (nc, nf, nz) = (nc as usize, nf as usize, nz as usize);
    let tail = f.len().checked_sub(tail as usize).filter(|t| *t >= nc + nf + nz)?;
    if degree <= 0 {
        return None;
    }
    let z = |list: &[f64], k: usize, n: usize| if list.len() == n { list[k] } else { 0.0 };
    if nc < 4 {
        // yalnız geçiş noktaları: eğri onlardan geçirilir
        let fz = &f[nc + nf + nz..tail];
        let p: Vec<_> = f[nc..nc + nf].chunks_exact(2).enumerate().map(|(k, q)| [q[0], q[1], z(fz, k, nf / 2)]).collect();
        return Nurbs::through(&p, flag & 1 != 0);
    }
    let n = nc / 2;
    let (knots, w) = f[tail..].split_at_checked(n + degree as usize + 1)?;
    let cz = &f[nc + nf..nc + nf + nz];
    let point = |(k, q): (usize, &[f64])| [q[0], q[1], z(cz, k, n), w.get(k).copied().unwrap_or(1.0)];
    Nurbs::new(degree as usize, knots.to_vec(), f[..nc].chunks_exact(2).enumerate().map(point).collect())
}
/// [`curve`]'ün tersi: eğrinin sayıları. `fit`: eğrinin geçtiği noktalar (tutamak olarak kalır).
pub fn curve_data(c: &Nurbs, fit: &[[f64; 3]], closed: bool) -> (Vec<f64>, Vec<i32>) {
    let n = c.ctrl.len();
    let weighted = c.ctrl.iter().any(|p| p[3] != 1.0);
    let mut f: Vec<f64> = c.ctrl.iter().flat_map(|p| [p[0], p[1]]).collect();
    f.extend(fit.iter().flat_map(|p| [p[0], p[1]]));
    f.extend(c.ctrl.iter().map(|p| p[2]));
    f.extend(fit.iter().map(|p| p[2]));
    f.extend(&c.knots);
    if weighted {
        f.extend(c.ctrl.iter().map(|p| p[3]));
    }
    let tail = c.knots.len() + if weighted { n } else { 0 };
    (f, vec![closed as i32, 2 * n as i32, 2 * fit.len() as i32, n as i32, c.degree as i32, tail as i32])
}

/// Bozuk dosyadan okunabilenin dışında kalanlar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Damage {
    /// okunamayan nesne
    pub objects: usize,
    /// okunan ama sağlaması tutmayan nesne: değerleri yanlış olabilir (yalnız dosya denetiminde bakılır)
    pub suspect: usize,
    /// nesnelerin yeri dosyanın dizininden bulunamadı, dosya tarandı
    pub scanned: bool,
    /// dosyanın eksik baytları
    pub missing: u64,
}

/// Okunmuş çizim belgesi.
#[derive(Clone, Debug)]
pub struct Document {
    pub(crate) names: Vec<String>,
    pub(crate) name_index: HashMap<String, NameId>,
    pub layers: Vec<Layer>,
    pub(crate) layer_index: HashMap<String, u32>,
    pub(crate) line_types: Vec<LineType>,
    pub(crate) line_type_index: HashMap<String, u32>,
    /// STYLE ve LTYPE tabloları, dosyadaki haliyle; ad anahtarı [`crate::text::sym_key`]
    pub styles: Vec<TextStyle>,
    pub line_type_records: Vec<LineTypeRecord>,
    pub linetype_scale: f64,
    pub plinegen: bool,
    pub(crate) blocks: Vec<Block>,
    pub(crate) block_index: HashMap<String, u32>,
    /// bütün blok tanımlarının nesneleri (tek tablo; binlerce küçük blokta tablo başına yük olmaz)
    pub block_entities: EntityTable,
    /// model + kâğıt alanı nesneleri, dosya sırasıyla
    pub entities: EntityTable,
    /// dosyada olup türü okunmayan varlık sayısı (kaydedilirse kaybolur)
    pub unread: usize,
    /// bozuk dosyadan kurtarıldıysa eksikleri
    pub damage: Option<Damage>,
    /// okurken kullanıcıya bildirilecekler
    pub notes: Vec<Note>,
    /// her katmanın üçgenleri ayrı bir yüzeydir (LandXML); birlikte tek zemin sayılmaz
    pub separate_surfaces: bool,
    /// dosyada yazan ya da konumundan bulunan sistem (EPSG)
    pub system: Option<i32>,
    /// hakemin bildiği hal ([`Document::reduce`]): genişlik çizilmez, eğri ve elips kırık olarak kaydedilir
    pub reduced: bool,
}

/// Arayüzün çevirdiği not: kod ve metindeki yerler.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub code: &'static str,
    pub args: Vec<String>,
}

impl Default for Document {
    fn default() -> Self {
        Document {
            names: vec![],
            name_index: HashMap::new(),
            layers: vec![],
            layer_index: HashMap::new(),
            line_types: vec![],
            line_type_index: HashMap::new(),
            styles: vec![],
            line_type_records: vec![],
            linetype_scale: 1.0,
            plinegen: false,
            blocks: vec![],
            block_index: HashMap::new(),
            block_entities: EntityTable::default(),
            entities: EntityTable::default(),
            unread: 0,
            damage: None,
            notes: vec![],
            separate_surfaces: false,
            system: None,
            reduced: false,
        }
    }
}

impl Document {
    /// Belgeyi hakemin bildiği hale indirir: SPLINE noktalarının kırığıdır, yardımcı çizgi ve çizgi genişliği çizilmez.
    /// Yalnız karşılaştırma içindir.
    pub fn reduce(&mut self) {
        self.reduced = true;
        self.line_type_records.iter_mut().for_each(|l| l.elements.clear());
        self.layers.iter_mut().for_each(|l| l.more = LayerMore { frozen: l.more.frozen, ..LayerMore::default() });
        for t in [&mut self.entities, &mut self.block_entities] {
            t.widths.clear();
            t.transparency.clear();
            t.data.clear();
            for k in 0..t.len() {
                let i = t.i_at[k] as usize;
                match t.kind[k] {
                    Kind::Spline => t.i[i + 4] = 0,
                    Kind::Text | Kind::Attrib if t.i_at[k + 1] as usize > i + 5 => t.i[i + 5] = 0,
                    _ => {}
                }
            }
        }
    }
    pub fn intern(&mut self, s: &str) -> NameId {
        if let Some(i) = self.name_index.get(s) {
            return *i;
        }
        let i = NameId(u(self.names.len()));
        self.names.push(s.to_owned());
        self.name_index.insert(s.to_owned(), i);
        i
    }
    pub fn name(&self, i: NameId) -> Option<&str> {
        self.names.get(i.0 as usize).map(|s| s.as_str())
    }
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// Katmanın sırası (büyük/küçük harf ayrımsız).
    pub fn layer_id(&self, name: &str) -> Option<usize> {
        self.layer_index.get(&name.to_uppercase()).map(|k| *k as usize)
    }
    /// Katman (büyük/küçük harf ayrımsız); yoksa `new` ile eklenir.
    pub fn layer_or_insert(&mut self, name: &str, new: impl FnOnce() -> Layer) -> usize {
        let layers = &mut self.layers;
        *self.layer_index.entry(name.to_uppercase()).or_insert_with(|| {
            layers.push(new());
            u(layers.len()) - 1
        }) as usize
    }
    /// Katmanların adını, nesneleriyle (blokların içindekiler de) birlikte ve hep birden değiştirir: iki ad yer değiştirebilir.
    /// Aynı ada düşen iki katman kalacaksa yanlış.
    pub fn rename_layers(&mut self, list: &[(usize, String)]) -> bool {
        let mut key: Vec<String> = self.layers.iter().map(|l| l.name.to_uppercase()).collect();
        let mut to: HashMap<String, NameId> = HashMap::new();
        for (k, new) in list {
            let id = self.intern(new);
            to.insert(std::mem::replace(&mut key[*k], new.to_uppercase()), id);
        }
        let index: HashMap<String, u32> = key.into_iter().enumerate().map(|(i, n)| (n, u(i))).collect();
        if index.len() != self.layers.len() {
            return false;
        }
        // büyük/küçük harfi ayrı yazılmış adlar da aynı katmandır
        let of: Vec<Option<NameId>> = self.names.iter().map(|n| to.get(&n.to_uppercase()).copied()).collect();
        for t in [&mut self.entities, &mut self.block_entities] {
            for l in &mut t.layer {
                if let Some(id) = of.get(l.0 as usize).copied().flatten() {
                    *l = id;
                }
            }
        }
        self.layer_index = index;
        for (k, new) in list {
            self.layers[*k].name.clone_from(new);
        }
        true
    }
    /// Blok tanımlarında kullanılan katmanlar ([`Document::layers`] sırası).
    pub fn layers_in_blocks(&self) -> HashSet<usize> {
        let ids: HashSet<NameId> = self.block_entities.layer.iter().copied().collect();
        ids.iter().filter_map(|n| self.layer_id(self.name(*n)?)).collect()
    }
    /// "0" katmanı her çizimde vardır.
    pub fn ensure_layer0(&mut self) {
        self.layer_or_insert("0", || Layer {
            name: "0".into(),
            color: crate::color::WHITE,
            visible: true,
            lineweight: -3,
            saved: LayerState::default(),
            linetype: None,
            locked: false,
            more: LayerMore::default(),
        });
    }

    /// Program içinde kurulan çizimin katmanı (varsa olanı).
    pub fn add_layer(&mut self, name: &str, argb: u32) -> NameId {
        let color = argb as i32;
        self.layer_or_insert(name, || Layer {
            name: name.into(),
            color,
            visible: true,
            lineweight: -3,
            saved: LayerState { color, ..Default::default() },
            linetype: None,
            locked: false,
            more: LayerMore::default(),
        });
        self.intern(name)
    }
    /// Yalnız ilk `n` katman kalır.
    pub fn truncate_layers(&mut self, n: usize) {
        self.layers.truncate(n);
        self.layer_index.retain(|_, k| (*k as usize) < n);
    }
    /// Açık 3B çoklu çizgi.
    pub fn push_polyline3(&mut self, layer: NameId, points: &[[f64; 3]]) {
        if points.len() < 2 {
            return;
        }
        let e = &mut self.entities;
        points.iter().for_each(|p| e.push_fs(&[p[0], p[1], p[2], 0.0]));
        // köşe bayrakları 32
        [8, 0, 0].into_iter().chain(points.iter().map(|_| 32)).for_each(|i| e.push_i(i));
        e.finish(Kind::Polyline, &Common::on(layer), e.len() as u32);
    }
    pub fn push_point(&mut self, layer: NameId, p: [f64; 3], name: &str, code: &str) {
        let e = &mut self.entities;
        e.push_fs(&p);
        e.push_str(Some(&[name]));
        e.push_str(Some(&[code]));
        e.finish(Kind::Point, &Common::on(layer), e.len() as u32);
    }

    pub fn set_line_type(&mut self, l: LineType) {
        match self.line_type_index.get(&l.name) {
            Some(i) => self.line_types[*i as usize] = l,
            None => {
                self.line_type_index.insert(l.name.clone(), u(self.line_types.len()));
                self.line_types.push(l);
            }
        }
    }
    pub fn line_types(&self) -> &[LineType] {
        &self.line_types
    }
    pub fn line_type_id(&self, upper: &str) -> Option<u32> {
        self.line_type_index.get(upper).copied()
    }

    /// Aynı adlı tanım varsa yenisi geçerlidir.
    pub fn set_block(&mut self, b: Block) {
        match self.block_index.get(&b.name) {
            Some(i) => self.blocks[*i as usize] = b,
            None => {
                self.block_index.insert(b.name.clone(), u(self.blocks.len()));
                self.blocks.push(b);
            }
        }
    }
    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }
    pub fn block(&self, name: &str) -> Option<&Block> {
        self.block_id(name).map(|i| &self.blocks[i])
    }
    /// Yaşayan bloğun sırası.
    pub fn block_id(&self, name: &str) -> Option<usize> {
        self.block_index.get(&name.to_uppercase()).map(|i| *i as usize).filter(|i| !self.blocks[*i].gone)
    }
    /// Tanımı yerinde değiştirir; adı aynı kalır.
    pub fn put_block(&mut self, i: usize, b: Block) {
        self.blocks[i] = b;
    }
    /// İçeriği tablonun sonuna ekler; aralığını verir.
    pub fn push_content(&mut self, list: &[crate::Entity]) -> Range<u32> {
        std::mem::swap(&mut self.entities, &mut self.block_entities);
        let first = u(self.entities.len());
        list.iter().for_each(|e| {
            self.push(e);
        });
        let end = u(self.entities.len());
        std::mem::swap(&mut self.entities, &mut self.block_entities);
        first..end
    }
    /// Yalnız ilk `blocks` tanım ve `entities` içerik nesnesi kalır.
    pub fn truncate_blocks(&mut self, blocks: usize, entities: usize) {
        self.blocks.truncate(blocks);
        self.block_index.retain(|_, k| (*k as usize) < blocks);
        self.block_entities.truncate(entities);
    }
}
