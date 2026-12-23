//! Çizim dosyası açma: biçim dosyanın imzasından tanınır (uzantıya bakılmaz), dosya belleğe eşlenir.

use pegax_model::Document;
use std::path::Path;

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Dxf(pegax_dxf::Error),
    Dwg(pegax_dwg::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "dosya okunamadı: {e}"),
            Error::Dxf(e) => e.fmt(f),
            Error::Dwg(e) => e.fmt(f),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Dosyayı yığına kopyalamadan okur.
pub fn read_file(path: &Path) -> Result<Document, Error> {
    with_bytes(path, read)?
}

pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    if pegax_dwg::is_dwg(bytes) {
        pegax_dwg::read(bytes).map_err(Error::Dwg)
    } else {
        pegax_dxf::read(bytes).map_err(Error::Dxf)
    }
}

/// Dosyanın baytlarını (belleğe eşlenmiş) verir.
pub fn with_bytes<T>(path: &Path, f: impl FnOnce(&[u8]) -> T) -> std::io::Result<T> {
    let file = std::fs::File::open(path)?;
    if file.metadata()?.len() == 0 {
        return Ok(f(&[])); // boş dosya eşlenemez
    }
    // SAFETY: eşleme yalnız bu işlev boyunca ve salt okunur kullanılır. Dosya bu sırada başka bir süreçte kısaltılırsa
    // işletim sistemi hata sinyali verebilir; belleğe eşleyerek okumanın bilinen ve kabul edilen sınırıdır.
    #[allow(unsafe_code)]
    let map = unsafe { memmap2::Mmap::map(&file)? };
    Ok(f(&map))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_comes_from_the_signature() {
        assert!(matches!(read(b"AC1009..."), Err(Error::Dwg(pegax_dwg::Error::Unsupported(v))) if v == "R11/R12"));
        assert!(matches!(read(b""), Err(Error::Dxf(pegax_dxf::Error::NotDxf))));
        assert_eq!(read(b"0\nSECTION\n2\nENTITIES\n0\nPOINT\n8\n0\n0\nEOF\n").unwrap().entities.len(), 1);
    }
}
