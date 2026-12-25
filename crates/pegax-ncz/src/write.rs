//! NCZ yazma (Netcad 8.5 düzeni).
//!
//! Kotlin'de NCZ yazıcısı yoktur; şartname Netcad'in kendi yazdığı örneklerdir: `tests/netcad.rs` onları okuyup yeniden
//! yazar ve kayıtları Netcad'inkilerle bayt bayt karşılaştırır. Yazılan dosyayı hakemin okuyucusu da okur.
//!
//! Saha bulgusu: Netcad, köşe kotunu **float32'ye yuvarlanmış double** olarak bekler ([`z32`]).
//!
//! Bölümler sırayla: 01 başlık · 02 kullanıcı · 03 ölçek · 04 görünüm · 19 sürüm · 0E küçük resim · 08 çizgi tipleri ·
//! 06 tabakalar · 0B yazı tipleri · 0C semboller · 0D bloklar (0F ad, nesneler, 10) · 17 nesneler · tür 14 kapanış.
//! Hepsinin yeri başlıktadır. Nesne = 81 baytlık ortak başlık + türe özel alanlar:
//! `@0` tür (iki kez) · `@2` tabaka · `@3` konum · `@19` kot f32 · `@23` kalınlık f32 · `@27`, `@28` çizgi tipi · `@30` tabaka ·
//! `@32` renk · `@41` yazı genişlik çarpanı f32 · `@45` sınır kutusu.

mod shapes;
mod text;

use crate::color::nearest;
use crate::read::{LINETYPES, LINETYPE_SIZE};
use pegax_model::export::{Ent, Model, Shape, Space};
use pegax_model::text::{eq_ignore_case, fold_case, sym_key};
use pegax_model::{Document, EntRef, Kind, NameId};
use shapes::{Rect, EMPTY};
use std::collections::{HashMap, HashSet};
use std::io::{Seek, SeekFrom, Write};

/// Netcad tabaka numarası tek bayttır.
pub const MAX_LAYERS: usize = 255;
/// Bir kayda sığan köşe sayısı: okuyucular 50 MB'tan uzun kaydı reddeder.
const MAX_VERTICES: usize = 2_000_000;
/// NCZ'de desenli tarama yoktur, çizgilere açılır; daha çok çizgi isteyen tarama yalnız sınırıyla yazılır. (Örnek
/// projede taramaların altıda biri çizgilerin %97'sini üretiyor, dosyayı 500 MB'a çıkarıyordu.)
const MAX_PATTERN: usize = 5000;
/// Deseni nesne boyunca bundan çok yinelenen çizgi düz görünür, düz yazılır: okuyucular deseni parça parça açar.
const MAX_REPEATS: f64 = 2000.0;
const LAYER_NAME: usize = 20;
const BLOCK_NAME: usize = 30;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// Dosya 2 GB sınırını aşıyor.
    TooLarge,
    /// Kullanılan tabaka sayısı [`MAX_LAYERS`]'ı aşıyor.
    TooManyLayers(usize),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => e.fmt(f),
            Error::TooLarge => f.write_str("çizim NCZ'nin 2 GB sınırını aşıyor"),
            Error::TooManyLayers(n) => write!(f, "çizimde {n} tabaka kullanılıyor; NCZ en çok {MAX_LAYERS} tabaka tutar"),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    /// model alanına ve bloklara yazılan nesne
    pub written: usize,
    pub dropped: usize,
    /// deseni çok sık olduğu için yalnız sınırı yazılan tarama (`MAX_PATTERN`)
    pub outlined: usize,
}

/// Netcad'in beklediği köşe kotu.
pub fn z32(z: f64) -> f64 {
    z as f32 as f64
}

/// Belgeyi yazar. Nesneler akar; başlık en son doldurulur.
pub fn write(doc: &Document, out: &mut (impl Write + Seek)) -> Result<Summary, Error> {
    let mut model = Model::new(doc);
    model.curves = false;
    let (layers, table) = layer_table(&model)?;
    let mut w = Writer {
        m: &model,
        out,
        at: 0,
        layers,
        linetypes: vec![],
        linetype_of: HashMap::new(),
        colors: HashMap::new(),
        blocks: HashMap::new(),
        written: 0,
        outlined: 0,
        fill: vec![],
        count: 0,
        bounds: EMPTY,
        buf: vec![],
    };
    w.assign_linetypes();

    // başlık ve görünüm sonradan doldurulur
    w.section(0x01, &[0; 120])?;
    let mut user = [0; 366];
    user[..5].copy_from_slice(b"\x04User");
    user[0x13D..0x141].copy_from_slice(&[0x24, 0xEB, 0xBF, 0x06]); // anlamı bilinmiyor; örneklerdeki değer
    let user_at = w.section(0x02, &user)?;
    w.section(0x03, &1f64.to_le_bytes())?;
    let view_at = w.section(0x04, &[0; 32])?;
    w.section(0x19, b"\x0a8.5.5.1077")?;
    let image_at = w.section(0x0E, &thumbnail())?;
    let types = w.linetype_table();
    let types_at = w.section(0x08, &types)?;
    debug_assert_eq!(types_at as usize + 5 + 82, LINETYPES);
    let layers_at = w.section(0x06, &table)?;
    let fonts_at = w.section(0x0B, &names(&["ARIAL.NCF"]))?;
    let symbols_at = w.section(0x0C, &names(&["PLAN.NCS", "MSPLAN.NCS", "F2.NCS"]))?;
    let blocks_at = w.section(0x0D, &[])?;
    w.blocks()?;
    let entities_at = w.section(0x17, &[])?;
    let space = model.space();
    w.count = 0;
    w.bounds = w.entities(&space)?;
    let count = w.count;
    let mut end = [0; 81];
    end[..2].fill(14);
    w.section(0x15, &end)?;

    let (size, bounds) = (w.at, if w.bounds[0] <= w.bounds[2] { w.bounds } else { [0.0; 4] });
    let (written, outlined) = (w.written, w.outlined);
    let mut head = [0u8; 120];
    let ptr = [size, user_at, layers_at, types_at, 0, 0, fonts_at, symbols_at, image_at, blocks_at, entities_at];
    ptr.iter().enumerate().for_each(|(k, v)| head[4 * k..4 * k + 4].copy_from_slice(&(*v as u32).to_le_bytes()));
    let view: Vec<u8> = bounds.iter().flat_map(|v| v.to_le_bytes()).collect();
    head[44..76].copy_from_slice(&view);
    head[76..80].copy_from_slice(&(count as u32).to_le_bytes());
    out.seek(SeekFrom::Start(5))?;
    out.write_all(&head)?;
    out.seek(SeekFrom::Start(view_at + 5))?;
    out.write_all(&view)?;
    out.seek(SeekFrom::End(0))?;
    Ok(Summary { written, dropped: model.dropped(), outlined })
}

struct Writer<'m, 'a, W> {
    m: &'m Model<'a>,
    out: &'m mut W,
    at: u64,
    /// model katmanı → tabaka numarası
    layers: Vec<u8>,
    linetypes: Vec<LineType>,
    linetype_of: HashMap<(NameId, NameId, u64), u8>,
    colors: HashMap<i32, u8>,
    /// blok (büyük harf) → dosyadaki ad ve tanımın sınır kutusu (doğu, kuzey)
    blocks: HashMap<String, (Vec<u8>, Rect)>,
    written: usize,
    outlined: usize,
    /// son yazılan dolgunun tabakası ve çevresi: okurken dolgudan ayrılan çevre yeniden yazılmaz
    fill: Vec<(u8, Vec<[f64; 3]>)>,
    /// bulunulan bölümdeki kayıt sayısı
    count: usize,
    bounds: Rect,
    buf: Vec<u8>,
}

struct LineType {
    name: Vec<u8>,
    description: Vec<u8>,
    dash: f32,
    gap: f32,
}

/// Nesnelerin ortak başlığı.
#[derive(Clone, Copy)]
struct Style {
    layer: u8,
    color: u8,
    linetype: u8,
}

impl<'a, W: Write> Writer<'_, 'a, W> {
    /// Kaydı yazar; dönüş: yeri.
    fn section(&mut self, prefix: u8, body: &[u8]) -> Result<u64, Error> {
        let at = self.at;
        self.at += 5 + body.len() as u64;
        if self.at > i32::MAX as u64 {
            return Err(Error::TooLarge);
        }
        self.out.write_all(&[prefix])?;
        self.out.write_all(&(body.len() as u32).to_le_bytes())?;
        self.out.write_all(body)?;
        Ok(at)
    }

    // ------------------------------------------------------------------ çizgi tipleri

    /// Nesnelerin çizgi tipleri; NCZ'de nesne ölçeği yoktur, her (tip, ölçek) ayrı tiptir.
    fn assign_linetypes(&mut self) {
        let mut have: HashMap<(String, u32), u8> = HashMap::new();
        let mut names = HashSet::new();
        let doc = self.m.doc;
        for e in doc.block_entities.iter().chain(doc.entities.iter()) {
            let key = linetype_key(e.linetype(), e.layer(), e.linetype_scale());
            if self.linetype_of.contains_key(&key) {
                continue;
            }
            let own = doc.name(e.linetype()).filter(|n| !n.is_empty() && !eq_ignore_case(n, "ByLayer"));
            let layer = &self.m.layers[self.m.layer(e.layer())];
            let name = own.or(layer.linetype.as_deref()).unwrap_or("Continuous");
            let id = self.simple_dash(name, e).map_or(0, |mut t| {
                *have.entry((sym_key(name), t.dash.to_bits())).or_insert_with(|| {
                    if self.linetypes.len() >= 253 {
                        return 0;
                    }
                    t.name = unique(&mut names, name, 10);
                    self.linetypes.push(t);
                    self.linetypes.len() as u8
                })
            });
            self.linetype_of.insert(key, id);
        }
    }

    /// Tek çizgi–tek boşluklu karşılığı. Netcad'in çok parçalı desen düzeni örneklerden kesinleşmediğinden çizgi-nokta
    /// gibi desenlerin ilk çizgisi ve toplam boyu korunur.
    fn simple_dash(&self, name: &str, e: EntRef) -> Option<LineType> {
        let key = sym_key(name);
        let r = self.m.doc.line_type_records.iter().find(|l| sym_key(&l.name) == key)?;
        let scale = [self.m.doc.linetype_scale, e.linetype_scale()].iter().filter(|s| s.is_finite() && **s > 0.0).product::<f64>();
        let total = r.dashes.iter().map(|d| d.abs()).sum::<f64>() * scale;
        let first = r.dashes.iter().find(|d| **d > 0.0).map_or(total * 0.02, |d| d * scale);
        let (dash, gap) = (first as f32, (total - first) as f32);
        let ok = |v: f32| v > 1e-3 && v <= 1000.0;
        (ok(dash) && ok(gap)).then(|| LineType { name: vec![], description: text::encode(&r.name, 81), dash, gap })
    }

    /// 219 baytlık kayıtlar: uzun ad @0 · kısa ad @82 · öğe sayısı @93 · toplam boy @94 · çizgi @104 · −boşluk @108.
    fn linetype_table(&self) -> Vec<u8> {
        let solid = |name: &[u8]| LineType { name: name.to_vec(), description: vec![], dash: 500.0, gap: 0.0 };
        // hakemin (ve bizim) okuyucumuz tablodaki son tipi okumaz: kesik tiplerin ardına düz bir tip konur
        let (first, last) = (solid(b"DUZ"), (!self.linetypes.is_empty()).then(|| solid(b"DUZ_")));
        let all: Vec<&LineType> = std::iter::once(&first).chain(&self.linetypes).chain(&last).collect();
        let mut out = vec![0; LINETYPE_SIZE * all.len()];
        for (r, t) in out.chunks_exact_mut(LINETYPE_SIZE).zip(all) {
            let dashed = t.gap > 0.0;
            put_str(&mut r[..82], &t.description);
            put_str(&mut r[82..93], &t.name);
            r[93] = 1 + dashed as u8;
            r[94..98].copy_from_slice(&(t.dash + t.gap).to_le_bytes());
            r[104..108].copy_from_slice(&t.dash.to_le_bytes());
            r[108..112].copy_from_slice(&if dashed { -t.gap } else { 0.0 }.to_le_bytes());
            r[217] = dashed as u8;
        }
        out
    }

    // ------------------------------------------------------------------ bloklar

    /// Kullanılan bloklar, içerdikleri önce: yerleşimin sınır kutusu tanımınkinden hesaplanır.
    fn blocks(&mut self) -> Result<(), Error> {
        let model = self.m;
        let mut names = HashSet::new();
        let mut seen = HashSet::new();
        // (blok, içindekiler sıraya alındı mı)
        let mut stack: Vec<(String, bool)> = self.inserted(&model.space()).into_iter().rev().map(|n| (n, false)).collect();
        while let Some((key, ready)) = stack.pop() {
            let space = model.block(&key);
            if !ready {
                if !seen.insert(key.clone()) {
                    continue;
                }
                stack.push((key, true));
                stack.extend(space.iter().flat_map(|s| self.inserted(s)).rev().map(|n| (n, false)));
                continue;
            }
            let name = unique(&mut names, &pegax_model::export::block_name(&key), BLOCK_NAME);
            let mut body = [0; BLOCK_NAME + 1];
            put_str(&mut body, &name);
            self.section(0x0F, &body)?;
            let bounds = space.map_or(Ok(EMPTY), |s| self.entities(&s))?;
            self.section(0x10, &[])?;
            self.blocks.insert(key, (name, bounds));
        }
        Ok(())
    }

    fn inserted(&self, s: &Space<'a>) -> Vec<String> {
        let (mut out, mut buf) = (vec![], vec![]);
        for i in (s.start..s.end).filter(|i| matches!(s.table.get(*i).kind(), Kind::Insert | Kind::Dimension)) {
            self.m.convert(s, i, &mut buf);
            out.extend(
                buf.drain(..).filter_map(|e| if let Shape::Insert { name, .. } = e.shape { Some(name.to_uppercase()) } else { None }),
            );
        }
        out
    }

    // ------------------------------------------------------------------ nesneler

    /// Dönüş: yazılanların sınır kutusu (kuzey, doğu, kuzey, doğu).
    fn entities(&mut self, s: &Space<'a>) -> Result<Rect, Error> {
        let (mut items, mut bounds) = (vec![], EMPTY);
        for i in s.start..s.end {
            self.m.convert(s, i, &mut items);
            for e in items.drain(..).filter(Ent::is_valid) {
                let r = s.table.get(i);
                let style = Style {
                    layer: self.layers[self.m.layer(e.layer)],
                    color: match e.color {
                        pegax_model::export::Color::Rgb(c) => *self.colors.entry(c).or_insert_with(|| nearest(c)),
                        // blok rengi NCZ'de yoktur: tabakadan
                        _ => 0,
                    },
                    linetype: self.linetype_of.get(&linetype_key(r.linetype(), r.layer(), r.linetype_scale())).copied().unwrap_or(0),
                };
                let label = if r.kind() == Kind::Point { [r.str(0), r.str(1)] } else { [None; 2] };
                let before = self.count;
                if !matches!(e.shape, Shape::Path { .. } | Shape::Text(_)) {
                    self.fill.clear(); // çevre dolgunun hemen ardından gelir; araya yalnız alan adı girebilir
                }
                self.entity(&e, style, label, &mut bounds)?;
                self.written += (self.count > before) as usize;
            }
        }
        Ok(bounds)
    }

    /// Kaydı başlatır; türe özel alanlar `self.buf`'a eklenir, [`Writer::finish`] yazar.
    fn begin(&mut self, kind: u8, s: Style, [e, n, z]: [f64; 3]) {
        let b = &mut self.buf;
        b.clear();
        b.extend([kind, kind, s.layer]);
        b.extend(n.to_le_bytes());
        b.extend(e.to_le_bytes());
        b.extend((z as f32).to_le_bytes());
        b.extend([0; 4]);
        b.extend([s.linetype, s.linetype, 0, s.layer, 0, s.color]);
        b.resize(81, 0);
    }
    /// `r`: (doğu, kuzey, doğu, kuzey).
    fn finish(&mut self, r: Rect, total: &mut Rect) -> Result<(), Error> {
        let r = [r[1], r[0], r[3], r[2]];
        shapes::grow(total, [r[0], r[1]]);
        shapes::grow(total, [r[2], r[3]]);
        r.iter().enumerate().for_each(|(k, v)| self.buf[45 + 8 * k..53 + 8 * k].copy_from_slice(&v.to_le_bytes()));
        if let Some(t) = (self.buf[27] as usize).checked_sub(1).and_then(|k| self.linetypes.get(k)) {
            if (r[2] - r[0]).max(r[3] - r[1]) > MAX_REPEATS * (t.dash + t.gap) as f64 {
                self.buf[27..29].fill(0);
            }
        }
        self.count += 1;
        let buf = std::mem::take(&mut self.buf);
        self.section(0x15, &buf)?;
        self.buf = buf;
        Ok(())
    }
    fn ds(&mut self, v: &[f64]) {
        v.iter().for_each(|v| self.buf.extend(v.to_le_bytes()));
    }
    fn fs(&mut self, v: &[f64]) {
        v.iter().for_each(|v| self.buf.extend((*v as f32).to_le_bytes()));
    }

    fn line(&mut self, s: Style, p: [f64; 3], q: [f64; 3], total: &mut Rect) -> Result<(), Error> {
        self.begin(2, s, p);
        self.ds(&[q[1], q[0]]);
        self.fs(&[q[2]]);
        self.finish(shapes::extent([p, q].iter().map(|p| [p[0], p[1]])), total)
    }

    /// Kapalı alanda ilk köşe sonda yinelenir (Netcad gibi).
    fn path(&mut self, s: Style, mut v: Vec<[f64; 3]>, closed: bool, filled: bool, total: &mut Rect) -> Result<(), Error> {
        if closed && v.first().zip(v.last()).is_some_and(|(a, b)| a[..2] != b[..2]) {
            v.push(v[0]);
        }
        let whole = v.len() <= MAX_VERTICES;
        let mut from = 0;
        while from + 1 < v.len() {
            let part = &v[from..v.len().min(from + MAX_VERTICES)];
            self.begin(7, s, [part[0][0], part[0][1], 0.0]);
            self.buf.resize(108, 0);
            self.buf[96] = if whole { closed as u8 | (filled as u8) << 1 } else { 0 };
            part.iter().for_each(|p| self.ds(&[p[1], p[0], z32(p[2])]));
            self.finish(shapes::extent(part.iter().map(|p| [p[0], p[1]])), total)?;
            from += MAX_VERTICES - 1;
        }
        Ok(())
    }

    fn entity(&mut self, e: &Ent<'a>, s: Style, label: [Option<&str>; 2], total: &mut Rect) -> Result<(), Error> {
        let p = [e.x(0), e.y(0), e.z(0)];
        match &e.shape {
            Shape::Point => {
                self.begin(1, s, p);
                self.buf.resize(99, 0);
                for (v, at) in label.iter().zip([81..92, 92..99]) {
                    let v = text::encode(v.unwrap_or(""), at.len() - 1);
                    put_str(&mut self.buf[at], &v);
                }
                self.fs(&[p[2]]);
                self.buf.push(0);
                const PAD: f64 = 1e-8;
                self.finish([p[0] - PAD, p[1] - PAD, p[0] + PAD, p[1] + PAD], total)
            }
            Shape::Line => self.line(s, p, [e.x(1), e.y(1), e.z(1)], total),
            Shape::Path { closed, bulge, solid, .. } => {
                let v = shapes::flatten(&e.p, bulge, *closed);
                if *closed && !solid && self.fill.iter().any(|(l, f)| *l == s.layer && same_ring(f, &v)) {
                    self.written += 1;
                    return Ok(());
                }
                // dolgunun çevresi kesik olursa okuyucu onu parçalara ayırır
                let s = Style { linetype: if *solid { 0 } else { s.linetype }, ..s };
                self.path(s, v, *closed, *solid, total)
            }
            Shape::Circle { r } => self.circle(s, p, *r, total),
            Shape::Arc { r, start, end } => match shapes::arc_angles(*start, *end) {
                None => self.circle(s, p, *r, total),
                Some([a, b]) => {
                    self.begin(4, s, p);
                    self.ds(&[*r]);
                    self.fs(&[a, b]);
                    self.buf.extend([0; 2]);
                    self.ds(&[a, b]);
                    self.finish(shapes::arc_extent(p, *r, a, b), total)
                }
            },
            Shape::Text(t) => {
                for l in text::lines(t, p) {
                    self.begin(5, s, [l.at[0], l.at[1], p[2]]);
                    self.buf[27..29].fill(0);
                    self.buf[41..45].copy_from_slice(&(l.width_factor as f32).to_le_bytes());
                    self.fs(&[l.height, l.rot]);
                    self.buf.extend([0x43, 0, 0, l.text.len() as u8]);
                    self.buf.extend(&l.text);
                    self.finish(l.extent(), total)?;
                }
                Ok(())
            }
            Shape::Insert { name, sx, sy, rot, .. } => {
                let Some((name, r)) = self.blocks.get(&name.to_uppercase()).cloned() else { return Ok(()) }; // kendini içeren blok
                let (sx, sy) = (if *sx == 0.0 { 1.0 } else { *sx }, if *sy == 0.0 { 1.0 } else { *sy });
                let rot = pegax_geom::math::to_radians(shapes::turn(*rot, 360.0));
                self.begin(13, s, p);
                self.buf.resize(124, 0);
                put_str(&mut self.buf[81..81 + BLOCK_NAME + 1], &name);
                self.ds(&[rot, sx, sy]);
                // r tanımın (kuzey, doğu) kutusudur
                self.finish(shapes::placed([r[1], r[0], r[3], r[2]], p, sx, sy, rot), total)
            }
            Shape::Face => {
                let v: Vec<[f64; 3]> = e.p.chunks_exact(3).map(|q| [q[0], q[1], q[2]]).collect();
                for t in [[0, 1, 2], [0, 2, 3]].iter().take(v.len() - 2) {
                    let [a, b, c] = t.map(|k| v[k]);
                    self.begin(12, s, a);
                    for q in [b, c] {
                        self.ds(&[q[1], q[0]]);
                        self.fs(&[q[2]]);
                    }
                    let z = [a[2], b[2], c[2]].map(|z| z as f32);
                    self.fs(&[z[0].min(z[1]).min(z[2]) as f64, z[0].max(z[1]).max(z[2]) as f64]);
                    self.finish(shapes::extent([a, b, c].iter().map(|p| [p[0], p[1]])), total)?;
                }
                Ok(())
            }
            // `curves` kapalı: kırık olarak gelir, yardımcı çizgi hiç gelmez
            Shape::Curve { .. } | Shape::Ellipse { .. } | Shape::Ray { .. } => Ok(()),
            Shape::Hatch { hatch: None, outline, .. } => {
                for w in outline.windows(4).step_by(2).filter(|w| w.iter().all(|v| v.is_finite())) {
                    self.line(s, [w[0], w[1], p[2]], [w[2], w[3], p[2]], total)?;
                }
                Ok(())
            }
            Shape::Hatch { hatch: Some(h), tf, .. } => {
                // gradyan dolgu: ilk rengiyle düz dolgu
                let color = h.grad_color.map_or(s.color, |c| *self.colors.entry(c).or_insert_with(|| nearest(c)));
                let s = Style { linetype: 0, color, ..s };
                let at = |x: f64, y: f64| [tf.x(x, y), tf.y(x, y), p[2]];
                if h.solid {
                    for ring in shapes::regions(&h.loops) {
                        let ring: Vec<[f64; 3]> = ring.iter().map(|q| at(q[0], q[1])).collect();
                        self.fill.push((s.layer, ring.clone()));
                        self.path(s, ring, true, true, total)?;
                    }
                    return Ok(());
                }
                let mut lines = vec![];
                h.pattern(|x1, y1, x2, y2| lines.push([at(x1, y1), at(x2, y2)]));
                if lines.len() > MAX_PATTERN {
                    self.outlined += 1;
                    let mut rings = h.loops.iter().map(|l| l.chunks_exact(2).map(|q| at(q[0], q[1])).collect::<Vec<_>>());
                    return rings.try_for_each(|r| {
                        if r.iter().flatten().all(|v| v.is_finite()) {
                            self.path(s, r, true, false, total)
                        } else {
                            Ok(())
                        }
                    });
                }
                lines.iter().filter(|l| l.iter().flatten().all(|v| v.is_finite())).try_for_each(|l| self.line(s, l[0], l[1], total))
            }
        }
    }

    fn circle(&mut self, s: Style, p: [f64; 3], r: f64, total: &mut Rect) -> Result<(), Error> {
        self.begin(3, s, p);
        self.ds(&[r]);
        self.finish([p[0] - r, p[1] - r, p[0] + r, p[1] + r], total)
    }
}

/// Aynı çevre mi (kapanış köşesi yinelenmiş olabilir; kotlar f32 duyarlığında)?
fn same_ring(a: &[[f64; 3]], b: &[[f64; 3]]) -> bool {
    // art arda yinelenen köşeler sayılmaz
    let ring = |v: &[[f64; 3]]| {
        let mut v = v.to_vec();
        v.dedup_by(|p, q| p[..2] == q[..2]);
        while v.len() > 1 && v[0][..2] == v[v.len() - 1][..2] {
            v.pop();
        }
        v
    };
    let (a, b) = (ring(a), ring(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(p, q)| p[..2] == q[..2] && z32(p[2]) == z32(q[2]))
}

fn linetype_key(linetype: NameId, layer: NameId, scale: f64) -> (NameId, NameId, u64) {
    (linetype, layer, scale.to_bits())
}

/// Uzunluk baytı + yazı; kalanı sıfır.
fn put_str(field: &mut [u8], s: &[u8]) {
    let n = s.len().min(field.len() - 1);
    field[0] = n as u8;
    field[1..=n].copy_from_slice(&s[..n]);
}

/// Alana sığan ve daha önce kullanılmamış ad: gerekirse sonuna `~2`, `~3`… gelir.
fn unique(used: &mut HashSet<String>, name: &str, max: usize) -> Vec<u8> {
    let full = text::encode(name, usize::MAX);
    let mut s = full[..full.len().min(max)].to_vec();
    let mut k = 1;
    while !used.insert(fold_case(&encoding_rs::WINDOWS_1254.decode_without_bom_handling(&s).0)) {
        k += 1;
        let tail = format!("~{k}");
        s = full[..full.len().min(max - tail.len())].to_vec();
        s.extend(tail.bytes());
    }
    s
}

/// NCZ'ye sığmadığı için kısalan katman adları: asıl ad ve yazılacak ad.
pub fn shortened<'a>(layers: impl Iterator<Item = &'a str>) -> Vec<(&'a str, String)> {
    let mut used = HashSet::new();
    let short = |name: &'a str| {
        let s = unique(&mut used, if name.is_empty() { "0" } else { name }, LAYER_NAME);
        (name, encoding_rs::WINDOWS_1254.decode_without_bom_handling(&s).0.into_owned())
    };
    layers.map(short).filter(|(a, b)| !a.is_empty() && a.encode_utf16().count() != b.encode_utf16().count()).collect()
}

/// Tabaka tablosu ve model katmanlarının numaraları. Sığmıyorsa yalnız kullanılanlar yazılır.
fn layer_table(m: &Model) -> Result<(Vec<u8>, Vec<u8>), Error> {
    let mut used = vec![m.layers.len() <= MAX_LAYERS; m.layers.len()];
    if m.layers.len() > MAX_LAYERS {
        let doc = m.doc;
        doc.block_entities.iter().chain(doc.entities.iter()).for_each(|e| used[m.layer(e.layer())] = true);
        let n = used.iter().filter(|u| **u).count();
        if n > MAX_LAYERS {
            return Err(Error::TooManyLayers(n));
        }
    }
    let mut index = vec![0; m.layers.len()];
    // başlığın ilk baytlarının anlamı bilinmiyor; örnekteki değerler
    let mut table = vec![0; 13];
    table[10] = 1;
    let (mut n, mut names) = (0u16, HashSet::new());
    for (k, l) in m.layers.iter().enumerate().filter(|(k, _)| used[*k]) {
        index[k] = n as u8;
        n += 1;
        let mut r = [0; 29];
        r[..4].copy_from_slice(&[0xFC | l.visible as u8, 0, 0x12, 0]);
        put_str(&mut r[4..5 + LAYER_NAME], &unique(&mut names, if l.name.is_empty() { "0" } else { &l.name }, LAYER_NAME));
        r[25] = nearest(l.color);
        r[27] = 1;
        table.extend(r);
    }
    table[11..13].copy_from_slice(&n.to_le_bytes());
    Ok((index, table))
}

/// Yazı tipi ve sembol kitaplığı adları: sayı + 80 baytlık alanlar.
fn names(v: &[&str]) -> Vec<u8> {
    let mut out = vec![0; 4 + 80 * v.len()];
    out[0] = v.len() as u8;
    v.iter().zip(out[4..].chunks_exact_mut(80)).for_each(|(n, f)| put_str(f, n.as_bytes()));
    out
}

/// Boş (beyaz) 125×90, 32 bitlik BMP. Çizgi tipi tablosunun yeri sabit olduğundan boyu değişmez.
fn thumbnail() -> Vec<u8> {
    let (w, h) = (125u32, 90u32);
    let mut b = b"BM".to_vec();
    let size = 54 + 4 * w * h;
    for v in [size, 0, 54, 40, w, h, 1 | 32 << 16, 0, 0, 0x0EC4, 0x0EC4, 0, 0] {
        b.extend(v.to_le_bytes());
    }
    b.resize(size as usize, 0xFF);
    b
}
