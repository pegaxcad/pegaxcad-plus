//! DWG okuma (R13–2018) ve yazma (R2000). Şartname: `kaynak/kotlin/Dwg*.kt`.
//!
//! Dosya yapısı kodu ACadSharp'tan (MIT, © 2021 Albert Domenech) uyarlanmıştır; lisans metni
//! [`ACADSHARP_LICENSE`] ile her dağıtıma girer. GPL lisanslı kaynaklara (LibreDWG vb.) bakılmaz.

mod bits;
mod codepages;
mod container;
mod dxf;
mod file;
mod object;
mod ole;
mod r2007;
mod text;
pub mod write;

use file::{File, Version};
use pegax_dxf::Sink;
use pegax_model::Document;

/// Dağıtılan her sürümde gösterilmesi gereken lisans metni.
pub const ACADSHARP_LICENSE: &str = include_str!("../../../third_party/ACadSharp-LICENSE.txt");

#[derive(Debug, PartialEq)]
pub enum Error {
    NotDwg,
    /// Okunmayan sürüm (adı: "R11/R12", "R10"…).
    Unsupported(String),
    /// Dosya yapısı bozuk. Tek tek bozuk nesneler hata değildir, atlanır.
    Corrupt(&'static str),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotDwg => f.write_str("dosya DWG değil"),
            Error::Unsupported(v) => write!(f, "DWG {v} okunmuyor"),
            Error::Corrupt(e) => write!(f, "bozuk DWG: {e}"),
        }
    }
}
impl std::error::Error for Error {}

/// DWG imzası: "AC1015", eski sürümlerde "AC1.2", "AC2.10", "MC0.0".
pub fn is_dwg(b: &[u8]) -> bool {
    b.len() >= 6 && (b.starts_with(b"AC") && b[2].is_ascii_digit() || b.starts_with(b"MC0.0"))
}

/// İmzadan sürüm adı; tanınmıyorsa imzanın kendisi.
pub fn version_name(b: &[u8]) -> String {
    let h = String::from_utf8_lossy(&b[..b.len().min(6)]);
    match &*h {
        "AC1006" => "R10",
        "AC1009" => "R11/R12",
        "AC1012" => "R13",
        "AC1014" => "R14",
        "AC1015" => "2000",
        "AC1018" => "2004",
        "AC1021" => "2007",
        "AC1024" => "2010",
        "AC1027" => "2013",
        "AC1032" => "2018",
        _ if ["AC1.", "AC2.", "MC0"].iter().any(|p| h.starts_with(p)) => "R2.x",
        _ => &h,
    }
    .to_owned()
}

/// Belgeye okur. `bytes` belleğe eşlenmiş dosya olabilir; nesneler yerinde çözülür.
pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    let mut b = pegax_dxf::Builder::default();
    let unread = write_dxf(bytes, &mut b)?;
    let mut doc = b.finish();
    doc.unread = unread;
    Ok(doc)
}

/// DXF kayıtları olarak yazar. Dönüş: türü okunmadığı için atlanan varlık sayısı.
pub fn write_dxf(bytes: &[u8], out: &mut impl Sink) -> Result<usize, Error> {
    if !is_dwg(bytes) {
        return Err(Error::NotDwg);
    }
    let version = match &bytes[..6] {
        b"AC1012" => Version::R13,
        b"AC1014" => Version::R14,
        b"AC1015" => Version::R2000,
        b"AC1018" => Version::R2004,
        b"AC1021" => Version::R2007,
        b"AC1024" => Version::R2010,
        b"AC1027" => Version::R2013,
        b"AC1032" => Version::R2018,
        _ => return Err(Error::Unsupported(version_name(bytes))),
    };
    let f = File::open(bytes, version).map_err(|e| Error::Corrupt(e.0))?;
    Ok(dxf::write(&f, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn license_text_is_embedded() {
        assert!(ACADSHARP_LICENSE.contains("MIT License"));
        assert!(ACADSHARP_LICENSE.contains("Albert Domenech"));
    }

    #[test]
    fn recognises_versions() {
        assert_eq!(read(b"AC1009 xxxx").unwrap_err(), Error::Unsupported("R11/R12".into()));
        assert_eq!(read(b"AC1.50").unwrap_err(), Error::Unsupported("R2.x".into()));
        assert_eq!(read(b"0\nSECTION").unwrap_err(), Error::NotDwg);
        assert!(matches!(read(b"AC1015"), Err(Error::Corrupt(_))));
    }
}
