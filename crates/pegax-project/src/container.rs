//! Kendi dosyalarımızın kabı: `.pegax`, `.pegaxyol`, `.pegaxyuzey`, `.pegaxkazi`.
//!
//! ```text
//! imza (8) · sürüm (u32) · bölüm sayısı (u32) · dizin · dizinin özeti (u64) · bölümler
//! dizin satırı: ad uzunluğu (u8), ad, yeri (u64), sıkışık boyu (u64), açık boyu (u64), sıkışık baytların özeti (u64)
//! bölüm: parça sayısı (u32), parça başına sıkışık boy (u32), deflate parçaları (her biri açıkken [`PIECE`] bayt)
//! ```
//!
//! Tanınmayan bölüm okunurken atlanır, kaydederken olduğu gibi yazılır. Parçalar çekirdeklere bölünür.

use crate::{Error, Stamp};
use std::io::{self, Write};
use std::sync::Arc;

pub const MAGIC: &[u8; 8] = b"PEGAX\r\n\x1a";
/// Kabın sürümü; bölümlerin içeriği kendi sürümünü taşır.
const VERSION: u32 = 3;
const PIECE: usize = 1 << 20;
/// hız önce gelir: çizim bölümü zaten sıkışık sütunlardır
const LEVEL: u8 = 3;

/// Bir bölüm, sıkışık haliyle. Kopyası baytları paylaşır.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub name: String,
    raw: u64,
    hash: u64,
    packed: Arc<[u8]>,
}

fn hash(b: &[u8]) -> u64 {
    u64::from_str_radix(&Stamp::of(b).hash, 16).unwrap_or(0)
}
fn corrupt(what: &str) -> Error {
    Error::Corrupt(what.to_owned())
}

/// `f`'i parçalara çekirdeklere bölerek uygular; sonuçlar sıradadır.
fn parallel<T: Send, R: Send>(list: Vec<T>, f: impl Fn(T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(list.len()).max(1);
    if cores == 1 {
        return list.into_iter().map(f).collect();
    }
    let size = list.len().div_ceil(cores);
    let mut parts: Vec<Vec<T>> = vec![];
    let mut it = list.into_iter().peekable();
    while it.peek().is_some() {
        parts.push(it.by_ref().take(size).collect());
    }
    let f = &f;
    std::thread::scope(|s| {
        let running: Vec<_> = parts.into_iter().map(|p| s.spawn(move || p.into_iter().map(f).collect::<Vec<R>>())).collect();
        running.into_iter().flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

impl Section {
    pub fn new(name: &str, bytes: &[u8]) -> Section {
        let pieces = parallel(bytes.chunks(PIECE).collect(), |b| miniz_oxide::deflate::compress_to_vec(b, LEVEL));
        let mut packed = (pieces.len() as u32).to_le_bytes().to_vec();
        pieces.iter().for_each(|p| packed.extend((p.len() as u32).to_le_bytes()));
        pieces.iter().for_each(|p| packed.extend_from_slice(p));
        Section { name: name.to_owned(), raw: bytes.len() as u64, hash: hash(&packed), packed: packed.into() }
    }
    pub fn json(name: &str, v: &impl serde::Serialize) -> Result<Section, Error> {
        serde_json::to_vec(v).map(|b| Section::new(name, &b)).map_err(|e| Error::Corrupt(e.to_string()))
    }
    /// İçeriğin özeti: aynı bölüm mü?
    pub fn stamp(&self) -> Stamp {
        Stamp { size: self.raw, hash: format!("{:016x}", self.hash) }
    }
    pub fn unpack(&self) -> Result<Vec<u8>, Error> {
        let bad = || corrupt(&self.name);
        let word = |k: usize| Some(u32::from_le_bytes(self.packed.get(4 * k..4 * k + 4)?.try_into().ok()?) as usize);
        let n = word(0).ok_or_else(bad)?;
        // parçaların boyları başta söylenir: sahte sayı belleği doldurmasın
        if n != (self.raw as usize).div_ceil(PIECE) || 4 * (n + 1) > self.packed.len() {
            return Err(bad());
        }
        let mut at = 4 * (n + 1);
        let mut pieces = vec![];
        for k in 0..n {
            let end = at.checked_add(word(k + 1).ok_or_else(bad)?).ok_or_else(bad)?;
            pieces.push(self.packed.get(at..end).ok_or_else(bad)?);
            at = end;
        }
        let open = parallel(pieces, |p| miniz_oxide::inflate::decompress_to_vec_with_limit(p, PIECE).ok());
        let out = open.into_iter().collect::<Option<Vec<_>>>().ok_or_else(bad)?.concat();
        if out.len() as u64 == self.raw {
            Ok(out)
        } else {
            Err(bad())
        }
    }
    pub fn read_json<T: serde::de::DeserializeOwned>(&self) -> Result<T, Error> {
        serde_json::from_slice(&self.unpack()?).map_err(|e| Error::Corrupt(format!("{}: {e}", self.name)))
    }
}

pub fn is_container(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// Bütün bölümler; sağlaması tutmayan bölümde hata.
pub fn read(bytes: &[u8]) -> Result<Vec<Section>, Error> {
    let mut at = MAGIC.len();
    let mut take = |n: usize| {
        let v = bytes.get(at..at.checked_add(n)?)?;
        at += n;
        Some(v)
    };
    let bad = || corrupt("dizin");
    let word = |b: Option<&[u8]>| b.and_then(|b| b.try_into().ok()).map(u32::from_le_bytes).ok_or_else(bad);
    let version = word(take(4))?;
    if version > VERSION {
        return Err(Error::Newer(version));
    }
    let count = word(take(4))?;
    let mut list = vec![];
    for _ in 0..count {
        let n = take(1).ok_or_else(bad)?[0] as usize;
        let name = std::str::from_utf8(take(n).ok_or_else(bad)?).map_err(|_| bad())?.to_owned();
        let mut long = || take(8).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes).ok_or_else(bad);
        list.push((name, long()?, long()?, long()?, long()?));
    }
    let end = 16 + list.iter().map(|l| l.0.len() + 33).sum::<usize>();
    let sum = take(8).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes).ok_or_else(bad)?;
    if hash(&bytes[..end]) != sum {
        return Err(bad());
    }
    let one = |(name, from, packed, raw, sum): (String, u64, u64, u64, u64)| {
        let part = bytes.get(from as usize..from.saturating_add(packed) as usize).filter(|p| hash(p) == sum);
        let packed = part.ok_or_else(|| corrupt(&name))?.into();
        Ok(Section { name, raw, hash: sum, packed })
    };
    list.into_iter().map(one).collect()
}

pub fn write(sections: &[Section], out: &mut impl Write) -> io::Result<()> {
    let mut head = MAGIC.to_vec();
    head.extend(VERSION.to_le_bytes());
    head.extend((sections.len() as u32).to_le_bytes());
    let mut at = (16 + sections.iter().map(|s| s.name.len() + 33).sum::<usize>() + 8) as u64;
    for s in sections {
        head.push(s.name.len() as u8);
        head.extend_from_slice(s.name.as_bytes());
        for v in [at, s.packed.len() as u64, s.raw, s.hash] {
            head.extend(v.to_le_bytes());
        }
        at += s.packed.len() as u64;
    }
    let sum = hash(&head);
    out.write_all(&head)?;
    out.write_all(&sum.to_le_bytes())?;
    sections.iter().try_for_each(|s| out.write_all(&s.packed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_come_back_and_damage_is_seen() {
        let big: Vec<u8> = (0..3 * PIECE + 17).map(|i| ((i * i) >> 7) as u8).collect();
        let list = [Section::new("BİR", &big), Section::new("BOŞ", &[]), Section::new("YARININ", b"tan\xC4\xB1nmayan")];
        let mut bytes = vec![];
        write(&list, &mut bytes).unwrap();
        let back = read(&bytes).unwrap();
        assert_eq!(back, list);
        assert_eq!(back[0].unpack().unwrap(), big);
        assert_eq!(back[1].unpack().unwrap(), b"");
        // tek bayt bozulsa da, dosya yarıda kesilse de fark edilir
        for k in (0..bytes.len()).step_by(bytes.len() / 61 + 1).chain([9, 20, bytes.len() - 1]) {
            let mut b = bytes.clone();
            b[k] ^= 0x40;
            assert!(!is_container(&b) || read(&b).is_err(), "{k}");
            assert!(read(&bytes[..k.max(8)]).is_err(), "{k}");
        }
        let mut newer = bytes.clone();
        newer[8] = 9;
        assert!(matches!(read(&newer), Err(Error::Newer(9))));
    }
}
