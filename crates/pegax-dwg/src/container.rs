//! 2004+ dosya kabı (AC1018, AC1024, AC1027, AC1032): şifreli başlık, sayfa haritası, bölüm haritası ve LZ77 ile
//! sıkıştırılmış sayfalar. ACadSharp'tan (MIT) uyarlanmıştır. 2007'nin kabı farklıdır: [`crate::r2007`].
//!
//! Nesne bölümü bütün olarak açılmaz: 43 MB'lık dosyada 622 MB tutabilir. Sayfalar gerektikçe çözülür ([`Paged`]).

use crate::bits::{Bad, Res};
use crate::file::Bytes;
use crate::r2007;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Bozuk dosyada belleği koruyan sınır: tek sayfa ya da bütün açılan küçük bölüm.
const MAX_SECTION: usize = 1 << 28;
/// Bellekte tutulan açılmış sayfa (her biri genelde 29 KB).
const CACHE: usize = 32;
/// Sayfa başlığı; veri bunun ardındadır.
const PAGE_HEADER: usize = 32;

fn i32_at(b: &[u8], at: usize) -> Res<i32> {
    let v = at.checked_add(4).and_then(|e| b.get(at..e)).ok_or(Bad("veri sonu aşıldı"))?;
    Ok(i32::from_le_bytes([v[0], v[1], v[2], v[3]]))
}
fn u32_at(b: &[u8], at: usize) -> Res<usize> {
    i32_at(b, at).map(|v| v as u32 as usize)
}
pub fn u64_at(b: &[u8], at: usize) -> Res<usize> {
    let v = u32_at(b, at)? as u64 | (u32_at(b, at + 4)? as u64) << 32;
    usize::try_from(v).ok().filter(|v| *v < 1 << 48).ok_or(Bad("geçersiz konum"))
}

/// Bölümün bir parçası: çözülmüş verideki yeri ve sayfasının dosyadaki yeri.
#[derive(Clone, Copy)]
pub struct Page {
    pub offset: usize,
    pub seek: Option<usize>,
    pub packing: Packing,
}

#[derive(Clone, Copy)]
pub enum Packing {
    Raw,
    Lz77,
    /// 2007: sıkıştırılmış ve çözülmüş boy
    R2007(usize, usize),
}

pub struct Section {
    pub size: usize,
    pub page_size: usize,
    pub pages: Vec<Page>,
}

pub struct Container<'a> {
    data: &'a [u8],
    sections: HashMap<String, Section>,
}

impl<'a> Container<'a> {
    pub fn open(data: &'a [u8], r2007: bool) -> Res<Self> {
        let sections = if r2007 { r2007::sections(data)? } else { Self::sections(data)? };
        Ok(Container { data, sections })
    }

    fn sections(data: &[u8]) -> Res<HashMap<String, Section>> {
        // 0x80: 0x6C baytlık şifreli başlık (doğrusal eşlik üreteci)
        let mut head = data.get(0x80..0x80 + 0x6C).ok_or(Bad("veri sonu aşıldı"))?.to_vec();
        let mut seed = 1u32;
        for b in &mut head {
            seed = seed.wrapping_mul(0x343FD).wrapping_add(0x269EC3);
            *b ^= (seed >> 16) as u8;
        }
        if !head.starts_with(b"AcFssFcAJMB") {
            return Err(Bad("DWG başlığı çözülemedi"));
        }
        let system_page = |at: usize| {
            let mut out = Vec::with_capacity(u32_at(data, at + 4)?.min(1 << 20));
            decompress(data, at + 20, &mut out, MAX_SECTION)?;
            Ok(out)
        };

        // sayfa haritası: (numara, boy); sayfalar 0x100'den ardışık. Eksi numara boşluktur
        let map = system_page(u64_at(&head, 84)? + 0x100)?;
        let mut seeks = HashMap::new();
        let (mut p, mut at) = (0, 0x100);
        while p + 8 <= map.len() {
            let (number, size) = (i32_at(&map, p)?, u32_at(&map, p + 4)?);
            p += 8;
            if number >= 0 {
                seeks.insert(number, at);
            } else {
                p += 16;
            }
            at += size;
        }

        let map = system_page(*seeks.get(&i32_at(&head, 92)?).ok_or(Bad("bölüm haritası yok"))?)?;
        let mut sections = HashMap::new();
        let mut q = 20;
        for _ in 0..i32_at(&map, 0)? {
            let mut s = Section { size: u64_at(&map, q)?, page_size: u32_at(&map, q + 12)?, pages: vec![] };
            let packing = if i32_at(&map, q + 20)? == 2 { Packing::Lz77 } else { Packing::Raw };
            let name = map.get(q + 32..q + 96).ok_or(Bad("veri sonu aşıldı"))?;
            let name = String::from_utf8_lossy(name.split(|b| *b == 0).next().unwrap_or(name)).into_owned();
            let n = i32_at(&map, q + 8)?;
            q += 96;
            for _ in 0..n {
                s.pages.push(Page { offset: u64_at(&map, q + 8)?, seek: seeks.get(&i32_at(&map, q)?).copied(), packing });
                q += 16;
            }
            sections.insert(name, s);
        }
        Ok(sections)
    }

    /// Küçük bölümün bütün içeriği.
    pub fn section(&self, name: &str) -> Res<Option<Vec<u8>>> {
        let Some(s) = self.sections.get(name) else { return Ok(None) };
        let mut out = vec![];
        for p in &s.pages {
            // atlanan sayfa sıfırdır
            if p.offset > out.len() {
                if p.offset > MAX_SECTION {
                    return Err(Bad("bölüm çok büyük"));
                }
                out.resize(p.offset, 0);
            }
            if let Some(seek) = p.seek {
                read_page(self.data, seek, p.packing, &mut out, MAX_SECTION)?;
            }
        }
        Ok(Some(out))
    }

    /// Sayfaları istendikçe açılan bölüm.
    pub fn paged(mut self, name: &str) -> Res<Option<Paged<'a>>> {
        let Some(mut s) = self.sections.remove(name) else { return Ok(None) };
        if s.page_size > MAX_SECTION {
            return Err(Bad("sayfa çok büyük"));
        }
        s.pages.sort_by_key(|p| p.offset);
        Ok(Some(Paged { data: self.data, section: s, cache: Default::default() }))
    }
}

/// Sayfanın çözülmüş verisini `out`'a ekler.
fn read_page(data: &[u8], seek: usize, packing: Packing, out: &mut Vec<u8>, max: usize) -> Res<()> {
    match packing {
        Packing::Raw => {}
        Packing::Lz77 => return decompress(data, seek + PAGE_HEADER, out, max),
        Packing::R2007(packed, size) => return r2007::read_page(data, seek, packed, size, out),
    }
    // veri boyu, sayfanın yerine bağlı maskeyle saklanır
    let n = (i32_at(data, seek + 8)? ^ 0x4164_536B ^ seek as i32).max(0) as usize;
    out.extend(data.get(seek + PAGE_HEADER..).and_then(|d| d.get(..n)).ok_or(Bad("veri sonu aşıldı"))?);
    Ok(())
}

/// Sayfa haritası bozuk dosyanın bölümleri: veri sayfaları kendi başlıklarından bulunur, bölüm numarasına göre birleştirilir.
/// Başlık, sayfanın dosyadaki yerine bağlı maskeyle saklanır: imza, bölüm numarası, sıkıştırılmış boy, sayfa boyu, bölümdeki yeri.
pub fn loose_pages(data: &[u8]) -> Vec<Vec<u8>> {
    const PAGE: i32 = 0x4163_043B;
    let mut sections: std::collections::BTreeMap<i32, Vec<(usize, usize)>> = Default::default();
    for seek in (0x100..data.len().saturating_sub(PAGE_HEADER)).step_by(PAGE_HEADER) {
        let field = |k: usize| i32_at(data, seek + 4 * k).map_or(0, |v| v ^ 0x4164_536B ^ seek as i32);
        let start = field(4);
        if field(0) == PAGE && start >= 0 && (start as usize) < MAX_SECTION {
            sections.entry(field(1)).or_default().push((start as usize, seek));
        }
    }
    let join = |mut pages: Vec<(usize, usize)>| {
        pages.sort_unstable();
        let mut out = vec![];
        for (start, seek) in pages {
            out.resize(start.max(out.len()), 0);
            let from = out.len();
            // bozuk sayfadan açılabilen kadarı kalır; sağlaması tutmayan nesne zaten alınmaz
            if read_page(data, seek, Packing::Lz77, &mut out, 1 << 20).is_err() && out.len() == from {
                let _ = read_page(data, seek, Packing::Raw, &mut out, 1 << 20);
            }
        }
        out
    };
    sections.into_values().map(join).collect()
}

/// Açılmış sayfa; bozuksa `None`.
type Opened = Option<Arc<Vec<u8>>>;

/// Önbellek, sayfa numarasına göre bölünmüştür: başka sayfaları okuyan iş parçacıkları birbirini beklemez.
const SHARDS: usize = 8;

pub struct Paged<'a> {
    data: &'a [u8],
    section: Section,
    /// en son kullanılan başta
    cache: [Mutex<Vec<(usize, Opened)>>; SHARDS],
}

impl Paged<'_> {
    fn page(&self, i: usize) -> Opened {
        let lock = || self.cache[i % SHARDS].lock().unwrap_or_else(|e| e.into_inner());
        let mut c = lock();
        if let Some(k) = c.iter().position(|(n, _)| *n == i) {
            c[..=k].rotate_right(1);
            return c[0].1.clone();
        }
        // açılırken kilit tutulmaz
        drop(c);
        let mut out = Vec::with_capacity(self.section.page_size.min(1 << 16));
        let max = (2 * self.section.page_size).max(1 << 20); // bozuk sayfa belleği doldurmasın
        let page = self.section.pages[i];
        let ok = page.seek.is_some_and(|s| read_page(self.data, s, page.packing, &mut out, max).is_ok());
        let page = ok.then(|| Arc::new(out));
        let mut c = lock();
        c.truncate(CACHE - 1);
        c.insert(0, (i, page.clone()));
        page
    }

    /// `at` konumundan en çok `len` bayt (bölüm sonunda kısalır); orada açılabilen sayfa yoksa `None`.
    pub fn slice(&self, at: usize, len: usize) -> Option<Bytes<'_>> {
        let len = len.min(self.section.size.checked_sub(at)?);
        let pages = &self.section.pages;
        let mut i = pages.partition_point(|p| p.offset <= at).checked_sub(1)?;
        let page = self.page(i)?;
        let start = at - pages[i].offset;
        if start >= page.len() {
            return None;
        }
        if start + len <= page.len() {
            return Some(Bytes::Page(page, start..start + len));
        }
        let mut out = page[start..].to_vec();
        while out.len() < len {
            i += 1;
            // yazılmamış sayfa sıfırdır (büyük nesnenin ortasına denk gelebilir)
            let next = pages.get(i).map_or(self.section.size, |p| p.offset) - at;
            out.resize(out.len().max(next.min(len)), 0);
            if out.len() == len {
                break;
            }
            let Some(page) = pages.get(i).and_then(|_| self.page(i)) else { break };
            out.extend(&page[..page.len().min(len - out.len())]);
        }
        Some(Bytes::Own(out))
    }
}

/// 2004+ LZ77. Bir eşleşmenin son baytının alt iki biti, ardından gelen değişmez bloğun boyudur (0: yeni işlem kodu).
fn decompress(src: &[u8], start: usize, out: &mut Vec<u8>, max: usize) -> Res<()> {
    let base = out.len(); // geri başvuru sayfa dışına çıkmaz
    let mut i = start;
    let mut next = |n: usize| -> Res<&[u8]> {
        let b = src.get(i..).and_then(|s| s.get(..n)).ok_or(Bad("sıkıştırılmış veri kısa"))?;
        i += n;
        Ok(b)
    };
    // uzun sayaç: her sıfır bayt 255 ekler
    macro_rules! long {
        ($add:expr) => {{
            let mut n = $add;
            loop {
                match next(1)?[0] {
                    0 => n += 0xFF,
                    b => break n + b as usize,
                }
            }
        }};
    }
    macro_rules! literal_count {
        ($op:expr) => {
            3 + if $op & 0xF == 0 { long!(0xF) } else { $op as usize & 0xF }
        };
    }
    let mut op = next(1)?[0];
    if op > 0x11 {
        out.extend(next(op as usize - 0x11)?);
        op = next(1)?[0];
    }
    if op & 0xF0 == 0 {
        let n = literal_count!(op);
        out.extend(next(n)?);
        op = next(1)?[0];
    }
    while op != 0x11 {
        let (count, distance);
        if !(0x10..0x40).contains(&op) {
            count = (op >> 4).wrapping_sub(1) as usize; // op < 0x10 bozuk veridir
            distance = (op as usize >> 2 & 3 | (next(1)?[0] as usize) << 2) + 1;
            if op < 0x10 {
                return Err(Bad("LZ77 işlem kodu"));
            }
        } else {
            let mask = if op < 0x20 { 7 } else { 0x1F };
            count = 2 + if op & mask == 0 { long!(mask as usize) } else { (op & mask) as usize };
            let high = if op < 0x20 { (((op & 8) as usize) << 11) + 0x4000 } else { 1 };
            let b = next(2)?;
            distance = (b[0] as usize >> 2 | (b[1] as usize) << 6) + high;
            op = b[0];
        }
        let from = out.len().checked_sub(distance).filter(|f| *f >= base).ok_or(Bad("LZ77 geri başvuru"))?;
        if out.len() + count > max {
            return Err(Bad("sayfa çok büyük"));
        }
        if distance >= count {
            out.extend_from_within(from..from + count);
        } else {
            // kaynak ile hedef örtüşür: yeni yazılan bayt da kopyalanır
            for k in from..from + count {
                out.push(out[k]);
            }
        }
        let mut literals = op as usize & 3;
        if literals == 0 {
            op = next(1)?[0];
            if op & 0xF0 == 0 {
                literals = literal_count!(op);
            }
        }
        if literals > 0 {
            out.extend(next(literals)?);
            op = next(1)?[0];
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &[u8]) -> Res<Vec<u8>> {
        let mut out = vec![];
        decompress(src, 0, &mut out, 10_000).map(|_| out)
    }

    #[test]
    fn literals_and_overlapping_matches() {
        // 4 değişmez, uzaklık 4 / uzunluk 3 + 1 değişmez, uzaklık 1 / uzunluk 9
        assert_eq!(run(b"\x01abcd\x4D\x00X\x27\x00\x00\x11").unwrap(), b"abcdabcXXXXXXXXXX");
        assert_eq!(run(b"\x14abc\x11").unwrap(), b"abc");
    }

    #[test]
    fn long_counts() {
        let mut src = vec![0, 0, 5]; // 3 + 15 + 255 + 5
        src.extend([7; 278]);
        src.extend([0x20, 0, 1, 0, 0, 0x11]); // 2 + 31 + 255 + 1
        assert_eq!(run(&src).unwrap(), [7; 278 + 289]);
    }

    #[test]
    fn far_distances_add_16k_and_32k() {
        for (op, distance) in [(0x12, 0x4000), (0x1A, 0x8000)] {
            let n: usize = distance + 2;
            let mut src = vec![0; 1 + (n - 19) / 255];
            src.push(((n - 19) % 255 + 1) as u8);
            let body: Vec<u8> = (0..n).map(|k| (k % 251) as u8).collect();
            src.extend(&body);
            src.extend([op, 0x00, 0x00, 0x11]); // uzunluk 4
            let mut out = vec![];
            decompress(&src, 0, &mut out, 100_000).unwrap();
            assert_eq!(out[n..], body[2..6]);
        }
    }

    #[test]
    fn missing_pages_read_as_zero() {
        // sıkıştırılmamış iki sayfa: 0–4 ve 8–12; arası yazılmamış
        let mut data = vec![0; 2 * 36];
        for (seek, body) in [(0usize, b"abcd"), (36, b"efgh")] {
            data[seek + 8..seek + 12].copy_from_slice(&(4 ^ 0x4164_536B ^ seek as i32).to_le_bytes());
            data[seek + 32..seek + 36].copy_from_slice(body);
        }
        let pages = [(0, 0), (8, 36)].map(|(offset, seek)| Page { offset, seek: Some(seek), packing: Packing::Raw }).to_vec();
        let section = Section { size: 14, page_size: 4, pages };
        let c = Container { data: &data, sections: HashMap::from([("x".into(), section)]) };
        assert_eq!(c.section("x").unwrap().unwrap(), b"abcd\0\0\0\0efgh");
        let p = c.paged("x").unwrap().unwrap();
        assert_eq!(&*p.slice(2, 8).unwrap(), b"cd\0\0\0\0ef");
        assert_eq!(&*p.slice(2, 4).unwrap(), b"cd\0\0");
        assert_eq!(&*p.slice(9, 2).unwrap(), b"fg");
        assert_eq!(&*p.slice(10, 99).unwrap(), b"gh\0\0");
        assert!(p.slice(5, 1).is_none() && p.slice(15, 1).is_none());
    }

    #[test]
    fn damage_is_an_error() {
        assert!(run(b"\x01ab").is_err());
        assert!(run(b"\x01abcd\x4C\x09\x11").is_err());
        assert!(run(b"").is_err());
    }
}
