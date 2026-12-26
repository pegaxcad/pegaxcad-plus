//! TrueType yazı tipi: ölçüler ve PDF'e gömülecek alt küme. Harf numaraları değişmez; kullanılmayan harflerin çizimi atılır.

use std::collections::BTreeSet;

/// Liberation Sans 2.1.5 (SIL OFL 1.1, `third_party/LiberationSans-OFL.txt`); ölçüleri Arial'inkilerle aynıdır.
static DATA: &[u8] = include_bytes!("../data/LiberationSans-Regular.ttf");

fn u16_at(d: &[u8], i: usize) -> usize {
    u16::from_be_bytes([d[i], d[i + 1]]) as usize
}
fn i16_at(d: &[u8], i: usize) -> i32 {
    i16::from_be_bytes([d[i], d[i + 1]]) as i32
}
fn u32_at(d: &[u8], i: usize) -> usize {
    u32::from_be_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]) as usize
}

pub struct Font {
    d: &'static [u8],
    pub units: f64,
    /// büyük harf yüksekliği / em
    pub cap: f64,
    pub ascent: f64,
    pub descent: f64,
    pub bbox: [f64; 4],
    long: bool,
    metrics: usize,
    pub glyphs: usize,
    /// `cmap` biçim 4 alt tablosunun yeri
    map: usize,
}

impl Font {
    pub fn new() -> Font {
        let mut f =
            Font { d: DATA, units: 1.0, cap: 0.7, ascent: 0.9, descent: -0.2, bbox: [0.0; 4], long: false, metrics: 0, glyphs: 0, map: 0 };
        let (head, hhea, maxp, os2, cmap) = (f.table(b"head"), f.table(b"hhea"), f.table(b"maxp"), f.table(b"OS/2"), f.table(b"cmap"));
        f.units = u16_at(head, 18) as f64;
        let em = |v: i32| v as f64 / f.units;
        f.bbox = [36, 38, 40, 42].map(|i| em(i16_at(head, i)));
        (f.ascent, f.descent) = (em(i16_at(hhea, 4)), em(i16_at(hhea, 6)));
        f.cap = em(i16_at(os2, 88));
        f.long = u16_at(head, 50) == 1;
        f.metrics = u16_at(hhea, 34);
        f.glyphs = u16_at(maxp, 4);
        f.map = (0..u16_at(cmap, 2)).map(|i| u32_at(cmap, 8 + 8 * i)).find(|o| u16_at(cmap, *o) == 4).expect("cmap 4");
        f
    }
    fn table(&self, tag: &[u8; 4]) -> &'static [u8] {
        (0..u16_at(self.d, 4))
            .map(|i| 12 + 16 * i)
            .find(|o| &self.d[*o..o + 4] == tag)
            .map_or(&[], |o| &self.d[u32_at(self.d, o + 8)..][..u32_at(self.d, o + 12)])
    }
    /// Harfin numarası; yazı tipinde yoksa 0 (boş kutu).
    pub fn glyph(&self, c: char) -> u16 {
        let Ok(c) = u16::try_from(c as u32) else { return 0 };
        let c = c as usize;
        let m = &self.table(b"cmap")[self.map..];
        let n = u16_at(m, 6) / 2;
        let Some(k) = (0..n).find(|k| u16_at(m, 14 + 2 * k) >= c) else { return 0 };
        let (start, delta, range) = (u16_at(m, 16 + 2 * n + 2 * k), u16_at(m, 16 + 4 * n + 2 * k), 16 + 6 * n + 2 * k);
        if start > c {
            return 0;
        }
        let g = match u16_at(m, range) {
            0 => c,
            r => match u16_at(m, range + r + 2 * (c - start)) {
                0 => return 0,
                g => g,
            },
        };
        ((g + delta) & 0xffff) as u16
    }
    /// Harfin genişliği / em.
    pub fn advance(&self, g: u16) -> f64 {
        u16_at(self.table(b"hmtx"), 4 * (g as usize).min(self.metrics - 1)) as f64 / self.units
    }
    /// Satırın genişliği / em.
    pub fn width(&self, s: &str) -> f64 {
        s.chars().map(|c| self.advance(self.glyph(c))).sum()
    }
    fn outline(&self, g: usize) -> &'static [u8] {
        let loca = self.table(b"loca");
        let at = |i: usize| if self.long { u32_at(loca, 4 * i) } else { 2 * u16_at(loca, 2 * i) };
        &self.table(b"glyf")[at(g)..at(g + 1)]
    }
    /// Yalnız verilen harflerin çizimini taşıyan yazı tipi dosyası.
    pub fn subset(&self, used: impl IntoIterator<Item = u16>) -> Vec<u8> {
        let mut keep = BTreeSet::from([0usize]);
        let mut todo: Vec<usize> = used.into_iter().map(usize::from).collect();
        while let Some(g) = todo.pop() {
            if !keep.insert(g) {
                continue;
            }
            // bileşik harfin (İ, ğ…) parçaları
            let o = self.outline(g);
            if o.len() < 12 || i16_at(o, 0) >= 0 {
                continue;
            }
            let mut p = 10;
            loop {
                let flags = u16_at(o, p);
                todo.push(u16_at(o, p + 2));
                p += 4 + if flags & 1 != 0 { 4 } else { 2 };
                p += match flags {
                    f if f & 8 != 0 => 2,
                    f if f & 0x40 != 0 => 4,
                    f if f & 0x80 != 0 => 8,
                    _ => 0,
                };
                if flags & 0x20 == 0 {
                    break;
                }
            }
        }
        let (mut glyf, mut loca) = (vec![], vec![]);
        for g in 0..self.glyphs {
            loca.extend((glyf.len() as u32).to_be_bytes());
            if keep.contains(&g) {
                glyf.extend_from_slice(self.outline(g));
                glyf.resize(glyf.len().next_multiple_of(4), 0);
            }
        }
        loca.extend((glyf.len() as u32).to_be_bytes());
        let mut head = self.table(b"head").to_vec();
        head[8..12].fill(0);
        head[50..52].copy_from_slice(&1u16.to_be_bytes());
        let same = |t: &[u8; 4]| (*t, self.table(t).to_vec());
        let tables = [
            same(b"cvt "),
            same(b"fpgm"),
            (*b"glyf", glyf),
            (*b"head", head),
            same(b"hhea"),
            same(b"hmtx"),
            (*b"loca", loca),
            same(b"maxp"),
            same(b"prep"),
        ];
        let sum = |d: &[u8]| {
            d.chunks(4).fold(0u32, |s, c| {
                let mut w = [0; 4];
                w[..c.len()].copy_from_slice(c);
                s.wrapping_add(u32::from_be_bytes(w))
            })
        };
        let n = tables.len();
        let mut out = vec![0, 1, 0, 0];
        for v in [n, 128, 3, 16 * n - 128] {
            out.extend((v as u16).to_be_bytes());
        }
        let mut at = 12 + 16 * n;
        for (tag, d) in &tables {
            out.extend(tag);
            for v in [sum(d), at as u32, d.len() as u32] {
                out.extend(v.to_be_bytes());
            }
            at += d.len().next_multiple_of(4);
        }
        let mut place = 0;
        for (tag, d) in &tables {
            if tag == b"head" {
                place = out.len() + 8;
            }
            out.extend(d);
            out.resize(out.len().next_multiple_of(4), 0);
        }
        let all = 0xB1B0_AFBAu32.wrapping_sub(sum(&out));
        out[place..place + 4].copy_from_slice(&all.to_be_bytes());
        out
    }
}

impl Default for Font {
    fn default() -> Self {
        Font::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beklenen değerler: Arial/Liberation Sans'ın AFM genişlikleri (1/1000 em).
    #[test]
    fn metrics_are_those_of_arial() {
        let f = Font::new();
        for (c, w) in [('A', 667), ('i', 222), ('0', 556), (' ', 278), ('W', 944), ('ğ', 556), ('İ', 278), ('ş', 500), ('m', 833)] {
            assert_eq!((f.width(&c.to_string()) * 1000.0).round() as i32, w, "{c}");
        }
        assert!((f.cap - 0.729).abs() < 0.045, "{}", f.cap);
        assert_eq!(f.glyph('\u{E123}'), 0);
        assert_eq!(f.glyph('😀'), 0);
    }

    #[test]
    fn subset_keeps_components() {
        let f = Font::new();
        let all = "Ölçek ğışİĞÜ 1:1000";
        let s = f.subset(all.chars().map(|c| f.glyph(c)));
        assert!(s.len() < 60_000, "{}", s.len());
        // okunabilir ve bütün parçaları yerinde: alt kümenin kendisi de yazı tipidir
        let sub = Font { d: Box::leak(s.into_boxed_slice()), long: true, ..Font::new() };
        for c in all.chars().chain("OcgsIGU".chars()) {
            assert_eq!(sub.outline(f.glyph(c) as usize).len(), f.outline(f.glyph(c) as usize).len().next_multiple_of(4), "{c}");
        }
        assert!(sub.outline(f.glyph('Q') as usize).is_empty());
    }
}
