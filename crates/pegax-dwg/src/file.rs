//! Dosya yapısı: sınıflar, çizim değişkenleri, nesne haritası. Bölümler R13–2000'de dosyada olduğu gibi, 2004'ten sonra
//! sıkıştırılmış sayfalardadır ([`crate::container`], 2007: [`crate::r2007`]).

use crate::bits::{Bad, Bits, Res};
use crate::container::{Container, Paged};
use crate::text::Charset;
use std::collections::HashMap;
use std::ops::{Deref, Range};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Version {
    /// R13 (AC1012)
    R13,
    /// R14 (AC1014)
    R14,
    /// 2000 (AC1015)
    R2000,
    /// 2004 (AC1018)
    R2004,
    /// 2007 (AC1021)
    R2007,
    /// 2010 (AC1024)
    R2010,
    /// 2013 (AC1027)
    R2013,
    /// 2018 (AC1032)
    R2018,
}

impl Version {
    /// Metinler ayrı akışta, UTF-16.
    pub fn unicode(self) -> bool {
        self >= Version::R2007
    }
}

/// Nesne verisi.
pub enum Store<'a> {
    Whole(&'a [u8]),
    /// taranacak bölümün bütünü
    Own(Vec<u8>),
    Paged(Box<Paged<'a>>),
}

/// Tek nesnenin baytları: dosyadan, açılmış sayfadan ya da sayfa sınırını aşıyorsa kopyadan.
pub enum Bytes<'a> {
    Slice(&'a [u8]),
    Page(Arc<Vec<u8>>, Range<usize>),
    Own(Vec<u8>),
}

impl Deref for Bytes<'_> {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Slice(b) => b,
            Bytes::Page(p, r) => &p[r.clone()],
            Bytes::Own(b) => b,
        }
    }
}

/// Nesne başı: (veri akışının başı, nesnenin bütün boyu, tutamaç akışının bit boyu). Boyutsuz nesnede `None`.
pub fn object_head(b: &[u8], v: Version) -> Res<Option<(u64, usize, u64)>> {
    let mut r = Bits::new(b, 0);
    let size = r.ms()?;
    if size <= 0 {
        return Ok(None);
    }
    let handles = if v >= Version::R2010 { r.mc()? as u64 } else { 0 };
    Ok(Some((r.pos, (r.pos / 8) as usize + size as usize + 2, handles))) // + sağlama
}

pub struct File<'a> {
    pub store: Store<'a>,
    pub version: Version,
    pub charset: Charset,
    pub ltscale: f64,
    pub plinegen: bool,
    /// sınıf numarası (≥ 500) → DXF adı (büyük harf)
    /// numara → DXF adı, varlık mı
    pub classes: Classes,
    /// tutamaç → dosyadaki yer; dosyadaki sırayla
    pub objects: Vec<(u64, i64)>,
}

/// Bölüm başındaki 16 baytlık imza.
pub const SENTINEL: u64 = 16;

impl<'a> File<'a> {
    pub fn open(data: &'a [u8], version: Version) -> Res<Self> {
        let mut r = Bits::new(data, 0x13 * 8);
        let charset = Charset::new(r.rs()?);
        if version >= Version::R2004 {
            return Self::open_paged(data, version, charset);
        }
        let n = r.rl()?;
        // 0 başlık, 1 sınıflar, 2 nesne haritası; aynı numara yinelenirse sonuncusu
        let mut sections = [None; 3];
        for _ in 0..n {
            let (num, seek, _size) = (r.rc()?, r.rlu()?, r.rlu()?);
            if let Some(s) = sections.get_mut(num as usize) {
                *s = Some(seek);
            }
        }
        let at = |s: u64| Bits::new(data, (s + SENTINEL) * 8);
        let classes = sections[1].map(|s| read_classes(at(s), version, 0, &charset)).unwrap_or_default();
        // çizim değişkenleri okunamazsa varsayılanlar geçerli
        let (ltscale, plinegen) = sections[0].and_then(|s| read_header(at(s), version, 0, &charset).ok().flatten()).unwrap_or((1.0, false));
        let objects = read_object_map(data, sections[2].ok_or(Bad("nesne haritası yok"))?)?;
        Ok(File { store: Store::Whole(data), version, charset, ltscale, plinegen, classes, objects })
    }

    fn open_paged(data: &'a [u8], version: Version, charset: Charset) -> Res<Self> {
        let maintenance = *data.get(0x0B).ok_or(Bad("veri sonu aşıldı"))?;
        let c = Container::open(data, version == Version::R2007)?;
        let classes = match c.section("AcDb:Classes")? {
            Some(b) => read_classes(Bits::new(&b, SENTINEL * 8), version, maintenance, &charset),
            None => HashMap::new(),
        };
        let header = c.section("AcDb:Header")?;
        let (ltscale, plinegen) = header
            .and_then(|b| read_header(Bits::new(&b, SENTINEL * 8), version, maintenance, &charset).ok().flatten())
            .unwrap_or((1.0, false));
        let objects = read_object_map(&c.section("AcDb:Handles")?.ok_or(Bad("nesne haritası yok"))?, 0)?;
        let store = Store::Paged(Box::new(c.paged("AcDb:AcDbObjects")?.ok_or(Bad("nesne bölümü yok"))?));
        Ok(File { store, version, charset, ltscale, plinegen, classes, objects })
    }

    /// Nesnenin kendi baytları: bozuk nesne komşusuna taşmaz. Konum bölüm dışındaysa ya da sayfası açılamıyorsa `None`.
    pub fn object(&self, offset: i64) -> Option<Bytes<'_>> {
        let at = usize::try_from(offset).ok()?;
        let whole = |d| -> Option<Bytes> {
            let b = <[u8]>::get(d, at..)?;
            let (_, len, _) = object_head(b, self.version).ok()??;
            Some(Bytes::Slice(&b[..len.min(b.len())]))
        };
        match &self.store {
            Store::Whole(d) => whole(d),
            Store::Own(d) => whole(d),
            Store::Paged(p) => {
                let (_, len, _) = object_head(&p.slice(at, 24)?, self.version).ok()??;
                p.slice(at, len)
            }
        }
    }
}

/// Yalnız LTSCALE ve PLINEGEN gerekir; öncekiler sırasıyla atlanır (sıra ODA belgesine göre).
pub fn read_header(mut r: Bits, v: Version, maintenance: u8, cs: &Charset) -> Res<Option<(f64, bool)>> {
    let (r14, r2004) = (v <= Version::R14, v >= Version::R2004);
    fn bits(r: &mut Bits, n: usize) -> Res<()> {
        (0..n).try_for_each(|_| r.bit().map(drop))
    }
    fn shorts(r: &mut Bits, n: usize) -> Res<()> {
        (0..n).try_for_each(|_| r.bs().map(drop))
    }
    r.rl()?; // boyut
    if long_size(v, maintenance) {
        r.rl()?;
    }
    if v.unicode() {
        r.rl()?; // bit cinsinden boyut
    }
    if v >= Version::R2013 {
        r.bll()?;
    }
    for _ in 0..4 {
        r.bd()?;
    }
    if !v.unicode() {
        for _ in 0..4 {
            r.tv(cs)?;
        }
    }
    r.bl()?;
    r.bl()?;
    shorts(&mut r, r14 as usize)?;
    if !r2004 {
        r.handle(0)?;
    }
    bits(&mut r, 2 + r14 as usize)?; // DIMASO, DIMSHO
    let plinegen = r.bit()?;
    bits(&mut r, 6 + (r14 || r2004) as usize)?; // ORTHOMODE … LIMCHECK
    bits(&mut r, 4 + 2 * r14 as usize)?; // USRTIMER, SKPOLY, ANGDIR, SPLFRAME
    bits(&mut r, 2 + r14 as usize)?; // MIRRTEXT, WORLDVIEW
    bits(&mut r, 3 + r14 as usize)?; // TILEMODE, PLIMCHECK, VISRETAIN
    bits(&mut r, 2)?; // DISPSILH, PELLIPSE
    shorts(&mut r, 1 + r14 as usize)?; // PROXYGRAPHICS
    shorts(&mut r, 5 + r14 as usize)?; // TREEDEPTH, LUNITS, LUPREC, AUNITS, AUPREC
    shorts(&mut r, 1 + r14 as usize)?; // ATTMODE
    shorts(&mut r, 1 + r14 as usize)?; // PDMODE
    if r2004 {
        for _ in 0..3 {
            r.bl()?;
        }
    }
    shorts(&mut r, 5)?; // USERI1–5
    shorts(&mut r, 14)?; // SPLINESEGS … TEXTQLTY
    let s = r.bd()?;
    Ok((s > 1e-9 && s < 1e7).then_some((s, plinegen)))
}

/// Boyutun üst yarısı da yazılı mı (2010'un sonraki yamaları ve 2018).
fn long_size(v: Version, maintenance: u8) -> bool {
    v >= Version::R2010 && maintenance > 3 || v >= Version::R2018
}

pub type Classes = HashMap<i32, (String, bool)>;

/// Bozuk kayıtta durur; o ana kadar okunan sınıflar geçerlidir.
pub fn read_classes(mut r: Bits, v: Version, maintenance: u8, cs: &Charset) -> Classes {
    let mut out = HashMap::new();
    let start = r.pos / 8;
    let Ok(size) = r.rlu() else { return out };
    // sınıf listesinin sonu (bit); 2007+ metinleri listenin ardındaki akıştadır
    let mut end = (start + 4 + size) * 8;
    let mut text = r.clone();
    let mut head = || -> Res<bool> {
        if long_size(v, maintenance) {
            r.rl()?;
        }
        if v.unicode() {
            let flag = (r.pos + r.rlu()?).checked_sub(1).ok_or(Bad("sınıflar"))?;
            if !text.seek_text(flag)? {
                return Ok(false);
            }
            end = text.pos;
            r.bl()?;
            r.bit()?;
        } else if v == Version::R2004 {
            r.bs()?;
            r.rc()?;
            r.rc()?;
            r.bit()?;
        }
        Ok(true)
    };
    if head() != Ok(true) {
        return out;
    }
    let mut next = || -> Res<bool> {
        let done = if v.unicode() { r.pos >= end } else { r.pos.div_ceil(8) >= end / 8 };
        if done {
            return Ok(false);
        }
        let num = r.bs()?;
        if num < 500 {
            return Ok(false);
        }
        r.bs()?; // sürüm
                 // uygulama, C++ sınıfı, DXF adı
        let mut tv = || if v.unicode() { text.tv_utf16() } else { r.tv(cs) };
        tv()?;
        tv()?;
        let dxf = tv()?;
        r.bit()?;
        let entity = r.bs()? == 0x1F2;
        if v >= Version::R2004 {
            for _ in 0..5 {
                r.bl()?;
            }
        }
        out.insert(num, (dxf.to_uppercase(), entity));
        Ok(true)
    };
    while next() == Ok(true) {}
    out
}

fn read_object_map(data: &[u8], start: u64) -> Res<Vec<(u64, i64)>> {
    let mut out = vec![];
    let mut p = start as usize;
    while let Some(&[a, b]) = data.get(p..).and_then(|d| d.first_chunk()) {
        let size = u16::from_be_bytes([a, b]) as usize;
        if size <= 2 {
            break;
        }
        let mut r = Bits::new(data, (p as u64 + 2) * 8);
        let last = (p + 2 + (size - 2).min(2032)) as u64;
        let (mut h, mut loc) = (0i64, 0i64);
        while r.pos / 8 < last {
            let dh = r.mc()?;
            h = h.wrapping_add(dh);
            loc = loc.wrapping_add(r.smc()?);
            if dh > 0 {
                out.push((h as u64, loc));
            }
        }
        p += size + 2;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_map_accumulates_signed_offsets_per_section() {
        // bölüm 1: (+1,+100) (+2,−30) (0,+5: eklenmez); bölüm 2 sıfırdan başlar
        let mut d = vec![0, 9, 1, 0xE4, 0x00, 2, 0x5E, 0, 5];
        d.extend([0xAA, 0xBB]); // sağlama
        d.extend([0, 4, 9, 7, 0xAA, 0xBB, 0, 2]);
        assert_eq!(read_object_map(&d, 0).unwrap(), [(1, 100), (3, 70), (9, 7)]);
        assert!(read_object_map(&[0, 9, 0x80], 0).is_err());
    }
}
