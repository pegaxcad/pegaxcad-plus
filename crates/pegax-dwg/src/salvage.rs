//! Yapısı bozuk dosyada nesnelerin taranarak bulunması. Her nesne `boy (MS), veri, CRC` olarak durur: sağlaması tutan yer nesnedir.
//! 2004+ dosyada önce sayfalar kendi başlıklarından toplanır (2007'nin sayfaları başlıksızdır, taranamaz).

use crate::bits::Bits;
use crate::container::{loose_pages, Container};
use crate::file::{object_head, read_classes, read_header, Classes, File, Store, Version, SENTINEL};
use crate::object::Object;
use crate::text::Charset;
use crate::write::bits::crc;

/// Bölüm başı imzaları.
const CLASSES: [u8; 16] = [0x8D, 0xA1, 0xC4, 0xB8, 0xC4, 0xA9, 0xF8, 0xC5, 0xC0, 0xDC, 0xF4, 0x5F, 0xE7, 0xCF, 0xB6, 0x8A];
const HEADER: [u8; 16] = [0xCF, 0x7B, 0x1F, 0x23, 0xFD, 0xDE, 0x38, 0xA9, 0x5F, 0x7C, 0x68, 0xB8, 0x4E, 0x6D, 0x33, 0x5F];
/// Bir nesnenin en büyük boyu.
const LARGEST: usize = 1 << 24;

/// Nesnenin sağlaması tutuyor mu? `b`: nesnenin başından bölümün sonuna.
pub fn intact(b: &[u8], v: Version) -> Option<usize> {
    let (_, len, _) = object_head(b, v).ok()??;
    let end = len.checked_sub(2)?;
    let stored = b.get(end..len)?;
    (len <= LARGEST && crc(&b[..end]).to_le_bytes() == stored).then_some(len)
}

/// Nesnelerin başları. Bozuk yerde bayt bayt ilerlenir.
fn scan(f: &File, data: &[u8]) -> Vec<(u64, i64)> {
    let mut out = vec![];
    let mut at = 0;
    // anlamsız veride her baytta uzun sağlama hesaplanmasın
    let mut budget = data.len().saturating_mul(64);
    while at < data.len() && budget > 0 {
        let b = &data[at..];
        let len = object_head(b, f.version).ok().flatten().map_or(0, |h| h.1);
        // küçük boylarda sağlama rastgele tutabilir; en küçük nesne 8 bayttan uzundur
        if len > 8 && len <= LARGEST && len <= b.len() {
            budget = budget.saturating_sub(len);
            if intact(b, f.version).is_some() && Object::open(f, &b[..len]).is_ok() {
                out.push((0, at as i64));
                at += len;
                continue;
            }
        }
        at += 1;
    }
    out
}
fn find(data: &[u8], what: &[u8]) -> Option<u64> {
    data.windows(what.len()).position(|w| w == what).map(|p| p as u64)
}

impl<'a> File<'a> {
    /// Haritaya bakmadan açar; hiç nesne bulunamazsa `None`.
    pub fn salvage(data: &'a [u8], version: Version) -> Option<Self> {
        let charset = Charset::new(Bits::new(data, 0x13 * 8).rs().ok()?);
        let maintenance = *data.get(0x0B)?;
        let head = |b: &[u8], at: u64| read_header(Bits::new(b, (at + SENTINEL) * 8), version, maintenance, &charset).ok().flatten();
        let classes = |b: &[u8], at: u64| read_classes(Bits::new(b, (at + SENTINEL) * 8), version, maintenance, &charset);
        let make = |store: Store<'a>, classes: Classes, head: Option<(f64, bool)>, charset: Charset| {
            let (ltscale, plinegen) = head.unwrap_or((1.0, false));
            File { store, version, charset, ltscale, plinegen, classes, objects: vec![] }
        };
        let mut f = if version < Version::R2004 {
            let c = find(data, &CLASSES).map(|at| classes(data, at)).unwrap_or_default();
            let h = find(data, &HEADER).and_then(|at| head(data, at));
            make(Store::Whole(data), c, h, charset)
        } else {
            // bölüm haritası sağlamsa oradan, değilse sayfa başlıklarından
            let named = Container::open(data, version == Version::R2007).ok();
            let section = |n: &str| named.as_ref()?.section(n).ok()?.filter(|b| !b.is_empty());
            let loose = if section("AcDb:AcDbObjects").is_none() && version != Version::R2007 { loose_pages(data) } else { vec![] };
            let marked = |m: &[u8]| loose.iter().find(|b| b.starts_with(m)).cloned();
            let c = section("AcDb:Classes").or_else(|| marked(&CLASSES)).map(|b| classes(&b, 0)).unwrap_or_default();
            let h = section("AcDb:Header").or_else(|| marked(&HEADER)).and_then(|b| head(&b, 0));
            // nesne bölümü en büyük olandır
            let objects = section("AcDb:AcDbObjects").or_else(|| loose.into_iter().max_by_key(Vec::len))?;
            make(Store::Own(objects), c, h, charset)
        };
        f.objects = match &f.store {
            Store::Whole(d) => scan(&f, d),
            Store::Own(d) => scan(&f, d),
            Store::Paged(_) => vec![],
        };
        (!f.objects.is_empty()).then_some(f)
    }
    /// Sağlaması tutmayan nesne sayısı.
    pub fn suspects(&self) -> usize {
        let bad = |b: &[u8]| intact(b, self.version).is_none();
        self.objects.iter().filter(|(_, at)| self.object(*at).is_some_and(|b| bad(&b))).count()
    }
}
