//! R13–R2000 dosya yapısı: bölüm bulucu, sınıflar, çizim değişkenleri, nesne haritası.

use crate::bits::{Bad, Bits, Res};
use crate::text::Charset;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Version {
    /// R13 (AC1012)
    R13,
    /// R14 (AC1014)
    R14,
    /// 2000 (AC1015)
    R2000,
}

pub struct File<'a> {
    pub data: &'a [u8],
    pub version: Version,
    pub charset: Charset,
    pub ltscale: f64,
    pub plinegen: bool,
    /// sınıf numarası (≥ 500) → DXF adı (büyük harf)
    pub classes: HashMap<i32, String>,
    /// tutamaç → dosyadaki yer; dosyadaki sırayla
    pub objects: Vec<(u64, i64)>,
}

/// Bölüm başındaki 16 baytlık imza.
const SENTINEL: u64 = 16;

impl<'a> File<'a> {
    pub fn open(data: &'a [u8], version: Version) -> Res<Self> {
        let mut r = Bits::new(data, 0x13 * 8);
        let charset = Charset::new(r.rs()?);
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
        let classes = sections[1].map(|s| read_classes(at(s), &charset)).unwrap_or_default();
        // çizim değişkenleri okunamazsa varsayılanlar geçerli
        let (ltscale, plinegen) = sections[0].and_then(|s| read_header(at(s), version, &charset).ok().flatten()).unwrap_or((1.0, false));
        let objects = read_object_map(data, sections[2].ok_or(Bad("nesne haritası yok"))?)?;
        Ok(File { data, version, charset, ltscale, plinegen, classes, objects })
    }
}

/// Yalnız LTSCALE ve PLINEGEN gerekir; öncekiler sırasıyla atlanır (sıra ODA belgesine göre).
fn read_header(mut r: Bits, v: Version, cs: &Charset) -> Res<Option<(f64, bool)>> {
    let r14 = v <= Version::R14;
    fn bits(r: &mut Bits, n: usize) -> Res<()> {
        (0..n).try_for_each(|_| r.bit().map(drop))
    }
    fn shorts(r: &mut Bits, n: usize) -> Res<()> {
        (0..n).try_for_each(|_| r.bs().map(drop))
    }
    r.rl()?; // boyut
    for _ in 0..4 {
        r.bd()?;
    }
    for _ in 0..4 {
        r.tv(cs)?;
    }
    r.bl()?;
    r.bl()?;
    shorts(&mut r, r14 as usize)?;
    r.handle(0)?;
    bits(&mut r, 2 + r14 as usize)?; // DIMASO, DIMSHO
    let plinegen = r.bit()?;
    bits(&mut r, 6 + r14 as usize)?; // ORTHOMODE … LIMCHECK
    bits(&mut r, 4 + 2 * r14 as usize)?; // USRTIMER, SKPOLY, ANGDIR, SPLFRAME
    bits(&mut r, 2 + r14 as usize)?; // MIRRTEXT, WORLDVIEW
    bits(&mut r, 3 + r14 as usize)?; // TILEMODE, PLIMCHECK, VISRETAIN
    bits(&mut r, 2)?; // DISPSILH, PELLIPSE
    shorts(&mut r, 1 + r14 as usize)?; // PROXYGRAPHICS
    shorts(&mut r, 5 + r14 as usize)?; // TREEDEPTH, LUNITS, LUPREC, AUNITS, AUPREC
    shorts(&mut r, 1 + r14 as usize)?; // ATTMODE
    shorts(&mut r, 1 + r14 as usize)?; // PDMODE
    shorts(&mut r, 5)?; // USERI1–5
    shorts(&mut r, 14)?; // SPLINESEGS … TEXTQLTY
    let s = r.bd()?;
    Ok((s > 1e-9 && s < 1e7).then_some((s, plinegen)))
}

/// Bozuk kayıtta durur; o ana kadar okunan sınıflar geçerlidir.
fn read_classes(mut r: Bits, cs: &Charset) -> HashMap<i32, String> {
    let mut out = HashMap::new();
    let start = r.pos / 8;
    let Ok(size) = r.rlu() else { return out };
    let end = start + 4 + size;
    let mut next = || -> Res<bool> {
        if r.pos.div_ceil(8) >= end {
            return Ok(false);
        }
        let num = r.bs()?;
        if num < 500 {
            return Ok(false);
        }
        r.bs()?; // sürüm
        r.tv(cs)?; // uygulama
        r.tv(cs)?; // C++ sınıfı
        let dxf = r.tv(cs)?;
        r.bit()?;
        r.bs()?;
        out.insert(num, dxf.to_uppercase());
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
