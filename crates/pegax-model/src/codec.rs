//! Belgenin kayıpsız ikili hali: `.pegax` dosyasının çizim bölümü.
//!
//! Düzen, adlı sütunlardır: `ad uzunluğu (u8), ad, bayt sayısı (u64), içerik`. Tanınmayan sütun okunurken atlanır; anlamı değişecek
//! sütunun adı değişir. Sayılar küçük uçludur. Bayraklar ve silinmiş nesneler de olduğu gibi yazılır: sıralar (kimlikler) korunur.

use crate::document::{
    Block, Damage, Document, EntityTable, Kind, Layer, LayerMore, LayerState, LineType, LineTypeElement, LineTypeRecord, NameId, Note,
    TextStyle,
};
use crate::hatch::Hatch;
use std::collections::HashMap;
use std::ops::Range;

/// Okunamayan bölüm; ayrıntı, sütunun adıdır.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken(pub String);

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    /// Eleman sayısı; kalan bayttan çok olamaz (bozuk sayı belleği doldurmasın).
    fn count(&mut self, size: usize) -> Option<usize> {
        let n = u64::get(self)? as usize;
        (n.checked_mul(size.max(1))? <= self.0.len()).then_some(n)
    }
}

trait Bin: Sized {
    /// en az bayt sayısı
    const SIZE: usize = 1;
    fn put(&self, o: &mut Vec<u8>);
    fn get(r: &mut Reader) -> Option<Self>;
}
macro_rules! number {
    ($($t:ty),*) => {$(impl Bin for $t {
        const SIZE: usize = size_of::<$t>();
        fn put(&self, o: &mut Vec<u8>) { o.extend_from_slice(&self.to_le_bytes()) }
        fn get(r: &mut Reader) -> Option<Self> { Some(<$t>::from_le_bytes(r.take(size_of::<$t>())?.try_into().ok()?)) }
    })*};
}
number!(u8, i8, u32, i32, u64, f64);
impl Bin for bool {
    fn put(&self, o: &mut Vec<u8>) {
        o.push(*self as u8);
    }
    fn get(r: &mut Reader) -> Option<Self> {
        Some(u8::get(r)? != 0)
    }
}
impl Bin for usize {
    const SIZE: usize = 8;
    fn put(&self, o: &mut Vec<u8>) {
        (*self as u64).put(o);
    }
    fn get(r: &mut Reader) -> Option<Self> {
        usize::try_from(u64::get(r)?).ok()
    }
}
impl Bin for NameId {
    const SIZE: usize = 4;
    fn put(&self, o: &mut Vec<u8>) {
        self.0.put(o);
    }
    fn get(r: &mut Reader) -> Option<Self> {
        u32::get(r).map(NameId)
    }
}
impl Bin for Kind {
    fn put(&self, o: &mut Vec<u8>) {
        o.push(*self as u8);
    }
    fn get(r: &mut Reader) -> Option<Self> {
        KINDS.get(u8::get(r)? as usize).copied()
    }
}
/// [`Kind`]'ın değer sırası.
const KINDS: [Kind; 22] = {
    use Kind::*;
    [
        Other, Line, LwPolyline, Polyline, Circle, Arc, Point, Face3d, Solid, Trace, Text, Attrib, MText, Insert, Dimension, Ellipse,
        Spline, Leader, Ole2Frame, Hatch, Ray, Attdef,
    ]
};
impl Bin for String {
    const SIZE: usize = 8;
    fn put(&self, o: &mut Vec<u8>) {
        self.len().put(o);
        o.extend_from_slice(self.as_bytes());
    }
    fn get(r: &mut Reader) -> Option<Self> {
        let n = r.count(1)?;
        String::from_utf8(r.take(n)?.to_vec()).ok()
    }
}
impl<T: Bin> Bin for Vec<T> {
    const SIZE: usize = 8;
    fn put(&self, o: &mut Vec<u8>) {
        self.len().put(o);
        o.reserve(self.len() * T::SIZE);
        self.iter().for_each(|v| v.put(o));
    }
    fn get(r: &mut Reader) -> Option<Self> {
        let n = r.count(T::SIZE)?;
        (0..n).map(|_| T::get(r)).collect()
    }
}
impl<T: Bin> Bin for Box<[T]> {
    const SIZE: usize = 8;
    fn put(&self, o: &mut Vec<u8>) {
        self.len().put(o);
        self.iter().for_each(|v| v.put(o));
    }
    fn get(r: &mut Reader) -> Option<Self> {
        Vec::get(r).map(Vec::into_boxed_slice)
    }
}
impl<T: Bin> Bin for Box<T> {
    const SIZE: usize = T::SIZE;
    fn put(&self, o: &mut Vec<u8>) {
        (**self).put(o);
    }
    fn get(r: &mut Reader) -> Option<Self> {
        T::get(r).map(Box::new)
    }
}
impl<T: Bin> Bin for Option<T> {
    fn put(&self, o: &mut Vec<u8>) {
        self.is_some().put(o);
        self.iter().for_each(|v| v.put(o));
    }
    fn get(r: &mut Reader) -> Option<Self> {
        Some(if bool::get(r)? { Some(T::get(r)?) } else { None })
    }
}
impl<A: Bin, B: Bin> Bin for (A, B) {
    const SIZE: usize = A::SIZE + B::SIZE;
    fn put(&self, o: &mut Vec<u8>) {
        self.0.put(o);
        self.1.put(o);
    }
    fn get(r: &mut Reader) -> Option<Self> {
        Some((A::get(r)?, B::get(r)?))
    }
}
impl<T: Bin + Copy + Default, const N: usize> Bin for [T; N] {
    const SIZE: usize = T::SIZE * N;
    fn put(&self, o: &mut Vec<u8>) {
        self.iter().for_each(|v| v.put(o));
    }
    fn get(r: &mut Reader) -> Option<Self> {
        let mut v = [T::default(); N];
        for x in &mut v {
            *x = T::get(r)?;
        }
        Some(v)
    }
}
impl Bin for Range<u32> {
    const SIZE: usize = 8;
    fn put(&self, o: &mut Vec<u8>) {
        (self.start, self.end).put(o);
    }
    fn get(r: &mut Reader) -> Option<Self> {
        let (a, b) = Bin::get(r)?;
        Some(a..b)
    }
}
/// Seyrek tablo, anahtar sırasıyla: aynı belge hep aynı baytları verir.
impl<T: Bin> Bin for HashMap<u32, T> {
    const SIZE: usize = 8;
    fn put(&self, o: &mut Vec<u8>) {
        let mut keys: Vec<u32> = self.keys().copied().collect();
        keys.sort_unstable();
        keys.len().put(o);
        for k in keys {
            k.put(o);
            self[&k].put(o);
        }
    }
    fn get(r: &mut Reader) -> Option<Self> {
        let n = r.count(4 + T::SIZE)?;
        (0..n).map(|_| Some((u32::get(r)?, T::get(r)?))).collect()
    }
}
macro_rules! record {
    ($($t:ident { $($f:ident),* })*) => {$(impl Bin for $t {
        fn put(&self, o: &mut Vec<u8>) { $(self.$f.put(o);)* }
        fn get(r: &mut Reader) -> Option<Self> { Some($t { $($f: Bin::get(r)?),* }) }
    })*};
}
record! {
    LayerState { color, visible, lineweight }
    LayerMore { frozen, off, gone, no_plot, transparency, description }
    Layer { name, color, visible, lineweight, saved, linetype, locked, more }
    LineTypeElement { len, flags, scale, rot, dx, dy, text }
    LineType { name, total, elements }
    LineTypeRecord { name, description, total, dashes, elements }
    TextStyle { name, font, big_font, height, width, oblique, flags, generation }
    Block { name, base, entities, dynamic, gone }
    Hatch { loops, loop_flags, solid, lines, grad_color, name, angle, scale, transparency, style, kind }
    Damage { objects, suspect, scanned, missing }
}

/// Okuma notlarının bilinen kodları; tanınmayan not gösterilemez, atlanır.
const NOTES: [&str; 5] = ["damaged", "landxmlUnit", "landxmlFaces", "landxmlPlace", "landxmlSkipped"];

fn column(o: &mut Vec<u8>, name: &str, v: &impl Bin) {
    o.push(name.len() as u8);
    o.extend_from_slice(name.as_bytes());
    let at = o.len();
    0u64.put(o);
    v.put(o);
    let n = (o.len() - at - 8) as u64;
    o[at..at + 8].copy_from_slice(&n.to_le_bytes());
}

/// Sütunlar, adlarıyla.
type Columns<'a> = HashMap<&'a str, &'a [u8]>;
fn columns(bytes: &[u8]) -> Option<Columns<'_>> {
    let mut r = Reader(bytes);
    let mut out = HashMap::new();
    while !r.0.is_empty() {
        let n = u8::get(&mut r)? as usize;
        let name = std::str::from_utf8(r.take(n)?).ok()?;
        let n = r.count(1)?;
        out.insert(name, r.take(n)?);
    }
    Some(out)
}
fn need<T: Bin>(c: &Columns, name: &str) -> Result<T, Broken> {
    let broken = || Broken(name.to_owned());
    T::get(&mut Reader(c.get(name).ok_or_else(broken)?)).ok_or_else(broken)
}

macro_rules! table {
    ($($f:ident),*) => {
        impl EntityTable {
            fn encode(&self, prefix: &str, o: &mut Vec<u8>) {
                $(column(o, &format!("{prefix}{}", stringify!($f)), &self.$f);)*
            }
            fn decode(prefix: &str, c: &Columns) -> Result<EntityTable, Broken> {
                let t = EntityTable { $($f: need(c, &format!("{prefix}{}", stringify!($f)))?),* };
                if t.sound() { Ok(t) } else { Err(Broken(format!("{prefix}sınırlar"))) }
            }
        }
    };
}
table!(
    kind,
    flags,
    layer,
    color,
    true_color,
    lineweight,
    linetype,
    source,
    f_at,
    i_at,
    s_at,
    f,
    i,
    s,
    text,
    linetype_scale,
    normal,
    clip,
    hatch,
    outline,
    width,
    widths,
    tag,
    elevation,
    order,
    transparency,
    data
);

impl EntityTable {
    /// Sütun boyları ve havuz sınırları birbirini tutuyor mu? Tutmayan tablo sonradan taşma verirdi.
    fn sound(&self) -> bool {
        let n = self.kind.len();
        let same = [self.flags.len(), self.color.len(), self.true_color.len(), self.lineweight.len(), self.source.len()];
        let ends = |at: &[u32], len: usize| at.len() == n + 1 && at[0] == 0 && at.windows(2).all(|w| w[0] <= w[1]) && at[n] as usize == len;
        let texts = self.s.iter().all(|(a, l)| {
            *l == u32::MAX || (*a as usize).checked_add(*l as usize).is_some_and(|e| self.text.get(*a as usize..e).is_some())
        });
        same.iter().all(|k| *k == n)
            && self.layer.len() == n
            && self.linetype.len() == n
            && ends(&self.f_at, self.f.len())
            && ends(&self.i_at, self.i.len())
            && ends(&self.s_at, self.s.len())
            && texts
    }
}

pub fn encode(d: &Document) -> Vec<u8> {
    let mut o = Vec::with_capacity(d.entities.len() * 80 + 4096);
    column(&mut o, "names", &d.names);
    column(&mut o, "layers", &d.layers);
    column(&mut o, "lineTypes", &d.line_types);
    column(&mut o, "styles", &d.styles);
    column(&mut o, "lineTypeRecords", &d.line_type_records);
    column(&mut o, "lineTypeScale", &d.linetype_scale);
    column(&mut o, "plinegen", &d.plinegen);
    column(&mut o, "blocks", &d.blocks);
    d.block_entities.encode("b.", &mut o);
    d.entities.encode("e.", &mut o);
    column(&mut o, "unread", &d.unread);
    column(&mut o, "damage", &d.damage);
    let notes: Vec<(String, Vec<String>)> = d.notes.iter().map(|n| (n.code.to_owned(), n.args.clone())).collect();
    column(&mut o, "notes", &notes);
    column(&mut o, "separateSurfaces", &d.separate_surfaces);
    column(&mut o, "system", &d.system);
    o
}

pub fn decode(bytes: &[u8]) -> Result<Document, Broken> {
    let c = &columns(bytes).ok_or_else(|| Broken("dizin".into()))?;
    let names: Vec<String> = need(c, "names")?;
    let layers: Vec<Layer> = need(c, "layers")?;
    let line_types: Vec<LineType> = need(c, "lineTypes")?;
    let blocks: Vec<Block> = need(c, "blocks")?;
    let block_entities = EntityTable::decode("b.", c)?;
    if blocks.iter().any(|b| b.entities.start > b.entities.end || b.entities.end as usize > block_entities.len()) {
        return Err(Broken("blocks".into()));
    }
    // ilk kayıt geçerlidir: adı yinelenen katmanda okuyucular da böyledir
    fn index<'a>(l: impl Iterator<Item = String> + 'a) -> HashMap<String, u32> {
        let mut m = HashMap::new();
        l.enumerate().for_each(|(i, n)| {
            m.entry(n).or_insert(i as u32);
        });
        m
    }
    let notes: Vec<(String, Vec<String>)> = need(c, "notes")?;
    Ok(Document {
        name_index: names.iter().enumerate().map(|(i, n)| (n.clone(), NameId(i as u32))).collect(),
        layer_index: index(layers.iter().map(|l| l.name.to_uppercase())),
        line_type_index: index(line_types.iter().map(|l| l.name.clone())),
        block_index: index(blocks.iter().map(|b| b.name.clone())),
        names,
        layers,
        line_types,
        blocks,
        block_entities,
        styles: need(c, "styles")?,
        line_type_records: need(c, "lineTypeRecords")?,
        linetype_scale: need(c, "lineTypeScale")?,
        plinegen: need(c, "plinegen")?,
        entities: EntityTable::decode("e.", c)?,
        unread: need(c, "unread")?,
        damage: need(c, "damage")?,
        notes: notes.into_iter().filter_map(|(code, args)| Some(Note { code: NOTES.iter().find(|n| **n == code)?, args })).collect(),
        separate_surfaces: need(c, "separateSurfaces")?,
        system: need(c, "system")?,
        reduced: false,
    })
}
