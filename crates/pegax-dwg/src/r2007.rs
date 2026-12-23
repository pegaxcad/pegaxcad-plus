//! AutoCAD 2007 (AC1021) dosya kabı: Reed–Solomon (255,239 / 255,251) serpiştirilmiş sayfalar, 2007'ye özgü sıkıştırma,
//! UTF-16 bölüm adları. Şartname: `kaynak/kotlin/DwgContainer.kt` (Container21, Lz2007). Hata düzeltme kodu çözülmez:
//! bozuk olmayan dosyada veri baytları olduğu gibi okunur.

use crate::bits::{utf16, Bad, Res};
use crate::container::{u64_at, Packing, Page, Section};
use std::collections::HashMap;

/// Dosya başlığı ve ardından sayfalar.
const HEADER: usize = 0x80;
const PAGES: usize = 0x480;
/// Bir hata düzeltme bloğundaki veri baytı: sistem sayfaları, veri sayfaları.
const SYSTEM_BLOCK: usize = 239;
const DATA_BLOCK: usize = 251;
/// Bölümün çözülmüş boyu için sınır (hakemle aynı).
const MAX_SIZE: usize = 0x2f00_0000;

/// Serpiştirmeyi çözer: `blocks` bloğun ilk `n` veri baytı. Dosya sonundan sonrası sıfırdır.
fn deinterleave(data: &[u8], at: usize, blocks: usize, block: usize, n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n.min(data.len()));
    for i in 0..blocks {
        let rest = data.get(at.saturating_add(i)..).unwrap_or(&[]);
        let want = block.min(n - out.len());
        let start = out.len();
        out.extend(rest.iter().step_by(blocks).take(want));
        out.resize(start + want, 0);
    }
    out
}

/// Sayfa ya da bölüm haritası; veri `repeat` kez yinelenmiştir.
fn system_page(data: &[u8], at: usize, packed: usize, size: usize, repeat: usize) -> Res<Vec<u8>> {
    let stored = packed.next_multiple_of(8).checked_mul(repeat).filter(|n| *n <= data.len()).ok_or(Bad("2007 sistem sayfası"))?;
    if size > MAX_SIZE {
        return Err(Bad("2007 sistem sayfası"));
    }
    let blocks = stored.div_ceil(SYSTEM_BLOCK);
    let raw = deinterleave(data, at, blocks, SYSTEM_BLOCK, packed.min(blocks * SYSTEM_BLOCK));
    let mut out = vec![];
    if packed < size {
        decompress(&raw, size, &mut out)?;
    } else {
        out.extend(&raw[..size.min(raw.len())]);
        out.resize(size, 0);
    }
    Ok(out)
}

pub fn sections(data: &[u8]) -> Res<HashMap<String, Section>> {
    // başlık: 3 blok; 32. bayttan sonrası çoğu dosyada sıkıştırılmış
    let raw = deinterleave(data, HEADER, 3, SYSTEM_BLOCK, 3 * SYSTEM_BLOCK);
    let packed = i32::from_le_bytes([raw[24], raw[25], raw[26], raw[27]]);
    let body = &raw[32..];
    let mut head = vec![];
    if packed > 0 {
        decompress(&body[..body.len().min(packed as usize)], 0x110, &mut head)?;
    } else {
        head.extend(&body[..0x110]);
    }
    let f = |i: usize| u64_at(&head, 8 * i);
    let at = PAGES + f(7)?;
    if at >= data.len() || f(10)? == 0 || f(11)? == 0 {
        return Err(Bad("2007 başlığı çözülemedi"));
    }

    // sayfa haritası: (boy, kimlik) çiftleri; sayfalar ardışık
    let map = system_page(data, at, f(10)?, f(11)?, f(3)?)?;
    let mut seeks = HashMap::new();
    let mut at = PAGES;
    for p in map.chunks_exact(16) {
        let id: [u8; 8] = p[8..].try_into().unwrap_or_default();
        seeks.insert(u64::from_le_bytes(id), at);
        at += u64_at(p, 0)?;
    }

    let at = *seeks.get(&(f(24)? as u64)).ok_or(Bad("2007 bölüm haritası yok"))?;
    let map = system_page(data, at, f(22)?, f(25)?, f(27)?)?;
    let mut sections = HashMap::new();
    let mut p = 0;
    while p + 64 <= map.len() {
        let (Ok(size), Ok(name_len)) = (u64_at(&map, p), u64_at(&map, p + 32)) else { break };
        if name_len > 96 || size > MAX_SIZE {
            break;
        }
        let n = u64_at(&map, p + 56)?;
        p += 64;
        let name = &map[p..map.len().min(p + name_len.next_multiple_of(2))];
        let name = utf16(name).split('\0').next().unwrap_or_default().to_owned();
        p += name_len.next_multiple_of(2);
        let mut s = Section { size, page_size: 0, pages: vec![] };
        for _ in 0..n {
            if p + 56 > map.len() {
                break;
            }
            let v = |i: usize| u64_at(&map, p + 8 * i);
            let (offset, id, len, packed) = (v(0)?, v(2)?, v(3)?, v(4)?);
            if offset + len > size {
                return Err(Bad("2007 sayfa sınırı"));
            }
            s.page_size = s.page_size.max(len);
            s.pages.push(Page { offset, seek: seeks.get(&(id as u64)).copied(), packing: Packing::R2007(packed, len) });
            p += 56;
        }
        s.pages.sort_by_key(|p| p.offset);
        sections.insert(name, s);
    }
    Ok(sections)
}

/// Veri sayfasının `size` baytlık çözülmüş içeriğini `out`'a ekler.
pub fn read_page(data: &[u8], at: usize, packed: usize, size: usize, out: &mut Vec<u8>) -> Res<()> {
    if packed > data.len() {
        return Err(Bad("2007 sayfa boyu"));
    }
    // sıkıştırılmamış sayfa da serpiştirilmiştir
    let raw = deinterleave(data, at, packed.next_multiple_of(8).div_ceil(DATA_BLOCK), DATA_BLOCK, packed);
    if packed != size {
        return decompress(&raw, size, out);
    }
    out.extend(raw);
    Ok(())
}

/// `n` baytlık değişmez blok (n < 32): çıktının k. baytı kaynağın `ORDER[n][k]`. baytıdır (biçimin sabit verisi).
#[rustfmt::skip]
const ORDER: [&[u8]; 32] = [
    &[],
    &[0],
    &[1, 0],
    &[2, 1, 0],
    &[0, 1, 2, 3],
    &[4, 0, 1, 2, 3],
    &[5, 1, 2, 3, 4, 0],
    &[6, 5, 1, 2, 3, 4, 0],
    &[0, 1, 2, 3, 4, 5, 6, 7],
    &[8, 0, 1, 2, 3, 4, 5, 6, 7],
    &[9, 1, 2, 3, 4, 5, 6, 7, 8, 0],
    &[10, 9, 1, 2, 3, 4, 5, 6, 7, 8, 0],
    &[8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7],
    &[12, 8, 9, 10, 11, 0, 1, 2, 3, 4, 5, 6, 7],
    &[13, 9, 10, 11, 12, 1, 2, 3, 4, 5, 6, 7, 8, 0],
    &[14, 13, 9, 10, 11, 12, 1, 2, 3, 4, 5, 6, 7, 8, 0],
    &[8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[9, 10, 11, 12, 13, 14, 15, 16, 8, 0, 1, 2, 3, 4, 5, 6, 7],
    &[17, 9, 10, 11, 12, 13, 14, 15, 16, 1, 2, 3, 4, 5, 6, 7, 8, 0],
    &[18, 17, 16, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[16, 17, 18, 19, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[20, 16, 17, 18, 19, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[21, 20, 16, 17, 18, 19, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[22, 21, 20, 16, 17, 18, 19, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[16, 17, 18, 19, 20, 21, 22, 23, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[17, 18, 19, 20, 21, 22, 23, 24, 16, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[25, 17, 18, 19, 20, 21, 22, 23, 24, 16, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[26, 25, 17, 18, 19, 20, 21, 22, 23, 24, 16, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[24, 25, 26, 27, 16, 17, 18, 19, 20, 21, 22, 23, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[28, 24, 25, 26, 27, 16, 17, 18, 19, 20, 21, 22, 23, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[29, 28, 24, 25, 26, 27, 16, 17, 18, 19, 20, 21, 22, 23, 8, 9, 10, 11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7],
    &[30, 26, 27, 28, 29, 18, 19, 20, 21, 22, 23, 24, 25, 10, 11, 12, 13, 14, 15, 16, 17, 2, 3, 4, 5, 6, 7, 8, 9, 1, 0],
];

/// 2007 sıkıştırması: [değişmez blok][eşleşme]… Eşleşmenin son baytının alt üç biti, ardından gelen değişmez bloğun
/// boyudur (0: yeni işlem kodu). Çıktı `size` bayta sıfırla tamamlanır.
fn decompress(src: &[u8], size: usize, out: &mut Vec<u8>) -> Res<()> {
    let base = out.len();
    let end = base + size;
    let mut d = Reader { src, at: 0 };
    let mut op = d.u8()?;
    // başta 0x2X: iki bayt atlanır, ilk değişmez bloğun boyu üçüncüdedir
    let mut literals = 0;
    if op & 0xF0 == 0x20 {
        d.take(2)?;
        literals = (d.u8()? & 7) as usize;
        if literals == 0 {
            return Err(Bad("LZ2007 sıfır uzunluk"));
        }
    }
    'blocks: while !d.done() {
        if literals == 0 {
            literals = d.literal_run(op)?;
        }
        if out.len() + literals > end {
            return Err(Bad("LZ2007 taşma"));
        }
        // 32 baytlık gruplarda 8 baytlık dört parça ters sırada
        let block = d.take(literals)?;
        let groups = block.chunks_exact(32);
        let rest = groups.remainder();
        groups.for_each(|g| g.rchunks_exact(8).for_each(|q| out.extend(q)));
        out.extend(ORDER[rest.len()].iter().map(|k| rest[*k as usize]));
        if d.done() {
            break;
        }
        op = d.u8()?;
        loop {
            let (distance, count, tail) = d.matched(op)?;
            let from = out.len().checked_sub(distance).filter(|f| *f >= base).ok_or(Bad("LZ2007 geri başvuru"))?;
            if out.len() + count > end {
                return Err(Bad("LZ2007 taşma"));
            }
            if distance >= count {
                out.extend_from_within(from..from + count);
            } else {
                // kaynak ile hedef örtüşür
                for k in from..from + count {
                    out.push(out.get(k).copied().unwrap_or(0)); // uzaklık 0: henüz yazılmamış bayt
                }
            }
            literals = (tail & 7) as usize;
            if literals != 0 || d.done() {
                continue 'blocks;
            }
            op = d.u8()?;
            match op >> 4 {
                0 => continue 'blocks, // değişmez blok
                0xF => op &= 0x0F,     // zincirde uzun eşleşme böyle yazılır
                _ => {}
            }
        }
    }
    out.resize(end, 0);
    Ok(())
}

struct Reader<'a> {
    src: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn done(&self) -> bool {
        self.at >= self.src.len()
    }
    fn take(&mut self, n: usize) -> Res<&'a [u8]> {
        let b = self.src[self.at..].get(..n).ok_or(Bad("sıkıştırılmış veri kısa"))?;
        self.at += n;
        Ok(b)
    }
    fn u8(&mut self) -> Res<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Res<usize> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize)
    }

    /// 8 + kod; 0x0F'de ek baytlar.
    fn literal_run(&mut self, op: u8) -> Res<usize> {
        let mut n = op as usize + 8;
        if op == 0x0F {
            let b = self.u8()? as usize;
            n += b;
            let mut more = b == 0xFF;
            while more {
                let w = self.u16()?;
                n += w;
                more = w == 0xFFFF;
            }
        }
        Ok(n)
    }

    /// (uzaklık, uzunluk, son bayt). Biçimi kodun üst dört biti belirler.
    fn matched(&mut self, op: u8) -> Res<(usize, usize, u8)> {
        let low = (op & 0x0F) as usize;
        let high = |t: u8| (t & 0xF8) as usize;
        Ok(match op >> 4 {
            // 19–50 bayt
            0 => {
                let (d, t) = (self.u8()? as usize, self.u8()?);
                (d + ((high(t) & 0x78) << 5) + 1, low + 0x13 + (high(t) >> 3 & 0x10), t)
            }
            // 3–18 bayt
            1 => {
                let (d, t) = (self.u8()? as usize, self.u8()?);
                (d + (high(t) << 5) + 1, low + 3, t)
            }
            // 16 bit uzaklık
            2 if low & 8 == 0 => {
                let (d, t) = (self.u16()?, self.u8()?);
                (d, low + high(t), t)
            }
            2 => {
                let (d, mid, t) = (self.u16()? + 1, self.u8()? as usize, self.u8()?);
                (d, 0x100 + (low & 7) + (mid << 3) + (high(t) << 8), t)
            }
            // kısa: uzunluk üst dört bitte
            n => {
                let t = self.u8()?;
                (low + (high(t) << 1) + 1, n as usize, t)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &[u8], size: usize) -> Res<Vec<u8>> {
        let mut out = vec![];
        decompress(src, size, &mut out).map(|_| out)
    }

    #[test]
    fn literals_are_shuffled() {
        // 3 bayt ters sırada; kalan çıktı sıfır
        assert_eq!(run(b"\x20\0\0\x03cba", 5).unwrap(), b"abc\0\0");
        // 8 + 32: dört parça ters, artan 8 düz
        let src: Vec<u8> = [0x0F, 40 - 0x17].into_iter().chain(0..40).collect();
        let want: Vec<u8> = (24..32).chain(16..24).chain(8..16).chain(0..8).chain(32..40).collect();
        assert_eq!(run(&src, 40).unwrap(), want);
    }

    #[test]
    fn short_first_literal() {
        assert_eq!(run(b"\x20\0\0\x05bcdea", 5).unwrap(), b"abcde");
    }

    #[test]
    fn stored_size_is_rounded_to_eight() {
        // 250 bayt 256'ya tamamlanır: tek değil iki blok; sistem sayfasında 2 × 120 bayt da öyle
        let want: Vec<u8> = (0..250).map(|k| k as u8).collect();
        let mut page = vec![0xEE; 2 * 255];
        want.iter().enumerate().for_each(|(k, b)| page[2 * k] = *b);
        let mut out = vec![];
        read_page(&page, 0, 250, 250, &mut out).unwrap();
        assert_eq!(out, want);
        assert_eq!(system_page(&page, 0, 113, 113, 2).unwrap(), want[..113]);
    }

    #[test]
    fn long_literal_run() {
        let n = 0x17 + 0xFF + 0xFFFF + 1;
        let mut src = vec![0x0F, 0xFF, 0xFF, 0xFF, 1, 0];
        src.resize(6 + n, 7);
        assert_eq!(run(&src, n).unwrap(), vec![7; n]);
    }

    #[test]
    fn matches() {
        let start = b"\x20\0\0\x02ba"; // "ab"
        let go = |tail: &[u8], size| run(&[start, tail].concat(), size);
        assert_eq!(go(&[0x41, 0x01, b'c'], 7).unwrap(), b"abababc"); // uzaklık 2, uzunluk 4, 1 değişmez
        assert_eq!(go(&[0xF1, 0x00], 17).unwrap(), b"ab".repeat(9)[..17]); // değişmezden sonra 0xF: kısa, 15 bayt
        assert_eq!(go(&[0x31, 0x00, 0xF0, 0x01, 0x00], 24).unwrap()[..5], *b"ababa"); // zincirde 0xF: uzun, 19 bayt
        assert_eq!(go(&[0x10, 0x01, 0x00], 5).unwrap(), b"ababa");
        assert_eq!(go(&[0x01, 0x01, 0x80], 2 + 36).unwrap(), b"ab".repeat(19));
        assert_eq!(go(&[0x21, 0x02, 0x00, 0x08], 11).unwrap(), b"ab".repeat(6)[..11]);
        let n = 0x100 + 2 + (3 << 3) + 0x800;
        assert_eq!(go(&[0x2A, 0x01, 0x00, 0x03, 0x08], 2 + n).unwrap(), b"ab".repeat(1 + n / 2));
    }

    #[test]
    fn damage_is_an_error() {
        assert!(run(b"", 4).is_err());
        assert!(run(b"\x20\0\0\x00ab", 4).is_err());
        assert!(run(b"\x20\0\0\x03cba", 2).is_err());
        assert!(run(b"\x20\0\0\x02ba\x43\x00", 9).is_err());
        assert!(sections(&[0; 0x800]).is_err() && sections(&[]).is_err());
    }

    #[test]
    fn interleaving() {
        // 2 blok, blok başına 3 veri baytı; ilk 5 bayt istenir
        assert_eq!(deinterleave(b"_aAbBcCdD", 1, 2, 3, 5), b"abcAB");
        assert_eq!(deinterleave(b"ab", 0, 1, 4, 4), b"ab\0\0");
    }
}
