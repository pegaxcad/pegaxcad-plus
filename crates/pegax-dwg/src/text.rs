//! DWG kod sayfaları (dosya başlığındaki sıra numarasıyla).

use crate::codepages::upper_half;
use encoding_rs::Encoding;

const NAMES: [&str; 45] = [
    "",
    "US-ASCII",
    "ISO-8859-1",
    "ISO-8859-2",
    "ISO-8859-3",
    "ISO-8859-4",
    "ISO-8859-5",
    "ISO-8859-6",
    "ISO-8859-7",
    "ISO-8859-8",
    "ISO-8859-9",
    "IBM437",
    "IBM850",
    "IBM852",
    "IBM855",
    "IBM857",
    "IBM860",
    "IBM861",
    "IBM863",
    "IBM864",
    "IBM865",
    "IBM869",
    "Shift_JIS",
    "x-MacRoman",
    "Big5",
    "EUC-KR",
    "x-Johab",
    "IBM866",
    "windows-1250",
    "windows-1251",
    "windows-1252",
    "GB2312",
    "windows-1253",
    "windows-1254",
    "windows-1255",
    "windows-1256",
    "windows-1257",
    "x-windows-874",
    "Shift_JIS",
    "GB2312",
    "EUC-KR",
    "Big5",
    "x-Johab",
    "UTF-16LE",
    "windows-1258",
];

pub enum Charset {
    Ascii,
    Latin1,
    /// 0x80–0xFF karşılıkları; IBM864'te ayrıca % işareti Arapça yüzdedir
    Table {
        upper: Box<[char; 128]>,
        percent: char,
    },
    Multi(&'static Encoding),
}

impl Charset {
    /// Bilinmeyen numara windows-1252'dir. Johab (Kore, eski) desteklenmez: ASCII bölümü okunur.
    pub fn new(index: i32) -> Self {
        let name = usize::try_from(index).ok().and_then(|i| NAMES.get(i)).filter(|n| !n.is_empty()).unwrap_or(&"windows-1252");
        Self::named(name)
    }

    pub fn named(name: &str) -> Self {
        if let Some(t) = upper_half(name) {
            let mut upper = Box::new(['\u{FFFD}'; 128]);
            upper.iter_mut().zip(t.chars()).for_each(|(u, c)| *u = c);
            return Charset::Table { upper, percent: if name == "IBM864" { '\u{66A}' } else { '%' } };
        }
        match name {
            "ISO-8859-1" => Charset::Latin1,
            "US-ASCII" | "x-Johab" => Charset::Ascii,
            _ => Encoding::for_label(name.as_bytes()).map_or(Charset::Latin1, Charset::Multi),
        }
    }

    pub fn decode(&self, b: &[u8]) -> String {
        match self {
            Charset::Ascii => b.iter().map(|c| if c.is_ascii() { *c as char } else { '\u{FFFD}' }).collect(),
            Charset::Latin1 => b.iter().map(|c| *c as char).collect(),
            Charset::Table { upper, percent } => b
                .iter()
                .map(|c| match c {
                    b'%' => *percent,
                    0x80.. => upper[(c - 0x80) as usize],
                    _ => *c as char,
                })
                .collect(),
            Charset::Multi(e) => e.decode_without_bom_handling(b).0.into_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_page_resolves() {
        for (i, n) in NAMES.iter().enumerate().skip(1) {
            assert_eq!(Charset::new(i as i32).decode(if *n == "UTF-16LE" { b"A\0" } else { b"A" }), "A", "{n}");
            if let Some(t) = upper_half(n) {
                assert_eq!(t.chars().count(), 128, "{n}");
            }
        }
        for unknown in [-1, 0, 45, 9999] {
            assert_eq!(Charset::new(unknown).decode(b"\x80\x81"), "€\u{FFFD}");
        }
    }

    #[test]
    fn turkish_and_multibyte() {
        assert_eq!(Charset::new(33).decode(b"\xDD\xDE\xF0\xFD\xFE"), "İŞğış");
        assert_eq!(Charset::new(15).decode(b"\x98\x9E\x8D"), "İŞı"); // IBM857
        assert_eq!(Charset::new(22).decode(b"\x93\x8C"), "東");
        assert_eq!(Charset::new(19).decode(b"%"), "\u{66A}");
    }
}
