//! DXF okuma: metin → kayıtlar ([`record`]) → [`pegax_model::Document`] ([`reader`]).
//! Şartname: `kaynak/kotlin/DxfParser.kt`.

mod num;
mod reader;
mod record;

use pegax_model::Document;
use std::borrow::Cow;
use std::path::Path;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// İkili (binary) DXF desteklenmiyor.
    BinaryDxf,
    /// DXF kaydı bulunamadı.
    NotDxf,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "dosya okunamadı: {e}"),
            Error::BinaryDxf => f.write_str("Binary DXF desteklenmiyor, ASCII DXF olarak kaydedin"),
            Error::NotDxf => f.write_str("dosya DXF değil"),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Dosyayı belleğe eşleyerek okur (yığına kopyalanmaz; UTF-8 dosyada metin de kopyalanmaz).
pub fn read_file(path: &Path) -> Result<Document, Error> {
    let f = std::fs::File::open(path)?;
    if f.metadata()?.len() == 0 {
        return Err(Error::NotDxf);
    }
    // SAFETY: eşleme yalnız bu işlev boyunca ve salt okunur kullanılır. Dosya bu sırada başka bir süreçte kısaltılırsa
    // işletim sistemi hata sinyali verebilir; belleğe eşleyerek okumanın bilinen ve kabul edilen sınırıdır.
    #[allow(unsafe_code)]
    let map = unsafe { memmap2::Mmap::map(&f)? };
    read(&map)
}

pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err(Error::BinaryDxf);
    }
    let text = decode(bytes);
    let mut r = reader::Reader::default();
    let n = record::for_each(&text, |rec| r.feed(rec));
    if n == 0 {
        return Err(Error::NotDxf);
    }
    Ok(r.finish())
}

/// R2007+ DXF UTF-8'dir; eski Türkçe dosyalar genelde ANSI_1254.
fn decode(bytes: &[u8]) -> Cow<'_, str> {
    let t: Cow<str> = match std::str::from_utf8(bytes) {
        Ok(s) if !s.contains('\u{FFFD}') => s.into(),
        _ => {
            let s = encoding_rs::WINDOWS_1254.decode_without_bom_handling(bytes).0;
            // tanımsız kodlar Java'da U+FFFD olur, WHATWG tablosunda C1 denetim karakteri
            if s.contains(|c| matches!(c, '\u{80}'..='\u{9f}')) {
                s.replace(|c| matches!(c, '\u{80}'..='\u{9f}'), "\u{FFFD}").into()
            } else {
                s
            }
        }
    };
    if t.contains("\\U+") {
        pegax_model::text::unescape_unicode(&t).into_owned().into()
    } else {
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pegax_model::{tessellate, Drawing, Kind};

    pub(crate) fn dxf(body: &str) -> String {
        format!("0\nSECTION\n2\nENTITIES\n{}\n0\nENDSEC\n0\nEOF\n", body.trim().replace(' ', "\n"))
    }
    fn draw(s: &str) -> Drawing {
        tessellate(&read(s.as_bytes()).unwrap(), Default::default())
    }

    #[test]
    fn line_keeps_full_precision_in_document() {
        let d = read(dxf("0 LINE 8 YOL 10 434077.4745804798 20 4188031.270115923 30 12.5 11 1e3 21 -2.5 31 0").as_bytes()).unwrap();
        let e = d.entities.get(0);
        assert_eq!(e.kind(), Kind::Line);
        assert_eq!(e.f(), [434077.4745804798, 4188031.270115923, 12.5, 1000.0, -2.5, 0.0]);
        assert_eq!(d.name(e.layer()), Some("YOL"));
    }

    #[test]
    fn cp1254_and_escapes() {
        let mut b = dxf("0 TEXT 8 0 10 0 20 0 40 1 1 @").into_bytes();
        let k = b.iter().position(|c| *c == b'@').unwrap();
        b.splice(k..=k, *b"\xDE\xDD\\U+0131"); // Şİı
        let d = read(&b).unwrap();
        assert_eq!(d.entities.get(0).str(0), Some("Şİı"));
    }

    #[test]
    fn mirrored_arc_and_missing_layer() {
        let d = draw(&dxf("0 ARC 8 YENİ 10 5 20 0 40 1 50 0 51 90 230 -1"));
        assert_eq!(d.layers.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["0", "YENİ"]);
        assert_eq!(d.centers, [[-5.0, 0.0]]);
        assert!((d.bounds.min[0] + 6.0).abs() < 1e-12 && (d.bounds.max[1] - 1.0).abs() < 1e-12);
        assert_eq!(d.segment_count(), 18);
    }

    #[test]
    fn nested_block_inherits_color_and_layer() {
        let s = "0\nSECTION\n2\nTABLES\n0\nLAYER\n2\nA\n62\n3\n70\n0\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n\
                 0\nBLOCK\n2\nic\n10\n1\n20\n1\n0\nLINE\n8\n0\n62\n0\n10\n1\n20\n1\n11\n2\n21\n1\n0\nENDBLK\n\
                 0\nBLOCK\n2\nDIS\n10\n0\n20\n0\n0\nINSERT\n8\n0\n2\nIC\n10\n10\n20\n0\n0\nENDBLK\n0\nENDSEC\n";
        let d = draw(&(s.to_owned() + &dxf("0 INSERT 8 A 2 dis 10 100 20 200 41 2 42 2 50 90")));
        assert_eq!(d.buckets.len(), 1);
        assert_eq!(d.buckets[0].color, pegax_model::color::aci(3));
        assert_eq!(d.layers[d.buckets[0].layer as usize].name, "A");
        // (0..1, 0)+10 → ×2 → 90° döndür → (100, 220)…(100, 222)
        assert!((d.bounds.min[1] - 220.0).abs() < 1e-12 && (d.bounds.max[1] - 222.0).abs() < 1e-12);
        assert_eq!(d.block_refs.len(), 1);
    }

    #[test]
    fn rejects_other_files() {
        assert!(matches!(read(b"AutoCAD Binary DXF\r\n\x1a\0"), Err(Error::BinaryDxf)));
        assert!(matches!(read(b"\x89PNG\r\n"), Err(Error::NotDxf)));
    }
}
