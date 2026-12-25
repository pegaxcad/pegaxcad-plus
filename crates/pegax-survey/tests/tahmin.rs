//! T13.01: ayraç, ondalık işareti, karakter kodlaması ve sütun sırası dosyadan tahmin edilir.

use pegax_survey::points::{read, sniff, Decimal, Separator};
use pegax_survey::{decode_as, encoding, Encoding};

/// Aynı üç nokta dört ayraç, iki ondalık işareti ve iki kodlamayla: 16 dosya (virgülle ayrılanda ondalık virgül tırnaklıdır).
#[test]
fn format_is_guessed() {
    let points =
        [("P1", 465_123.456, 4_204_000.125, 943.5), ("P2", 465_180.5, 4_204_050.75, 944.25), ("P3", 465_201.01, 4_204_071.332, 941.875)];
    let mut n = 0;
    for (by, sep) in [(Separator::Tab, "\t"), (Separator::Semicolon, ";"), (Separator::Comma, ","), (Separator::Space, "  ")] {
        for decimal in [Decimal::Point, Decimal::Comma] {
            for code in [Encoding::Utf8, Encoding::Windows1254] {
                let number = |v: f64| match decimal {
                    Decimal::Point => format!("{v:.3}"),
                    Decimal::Comma if by == Separator::Comma => format!("\"{v:.3}\"").replace('.', ","),
                    Decimal::Comma => format!("{v:.3}").replace('.', ","),
                };
                let line = |p: &(&str, f64, f64, f64)| [p.0.to_owned(), number(p.1), number(p.2), number(p.3), "AĞAÇŞİ".into()].join(sep);
                let text = points.iter().map(line).collect::<Vec<_>>().join("\r\n");
                let bytes: Vec<u8> = match code {
                    Encoding::Utf8 => text.into_bytes(),
                    // kullanılan harflerin 1254'teki yeri
                    _ => text
                        .chars()
                        .map(|c| match c {
                            'Ğ' => 0xD0,
                            'Ç' => 0xC7,
                            'Ş' => 0xDE,
                            'İ' => 0xDD,
                            c => c as u8,
                        })
                        .collect(),
                };
                let what = format!("{by:?} {decimal:?} {code:?}");
                assert_eq!(encoding(&bytes), code, "{what}");
                let text = decode_as(&bytes, None);
                let f = sniff(&text);
                assert_eq!(f.separator, by, "{what}");
                if by != Separator::Comma {
                    assert_eq!(f.decimal, decimal, "{what}");
                }
                let l = read(&text, &f);
                assert!(l.bad.is_empty() && l.points.len() == 3, "{what}: {l:?}");
                for (p, q) in l.points.iter().zip(&points) {
                    assert_eq!((&p.name[..], p.at, p.z, &p.code[..]), (q.0, [q.1, q.2], Some(q.3), "AĞAÇŞİ"), "{what}");
                }
                n += 1;
            }
        }
    }
    assert_eq!(n, 16);
}
