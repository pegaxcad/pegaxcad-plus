//! Netcad NCZ okuma ve yazma. Okumanın şartnamesi: `kaynak/kotlin/NczReader.kt`.
//!
//! Biçim yalnız örnek dosyalardan çözülmüştür, dış kod kullanılmamıştır. Dosya, `önek (1 bayt), uzunluk (u32), içerik`
//! kayıtlarının zinciridir; sayılar küçük uçludur, koordinat sırası (kuzey, doğu) çiftidir. Alanlar için bkz. [`write`].

mod color;
mod read;
pub mod write;

use pegax_dxf::Sink;
use pegax_model::Document;

#[derive(Debug, PartialEq)]
pub enum Error {
    NotNcz,
    /// Başlıktaki dosya boyu tutmuyor: yarım kopyalanmış ya da bozuk.
    Truncated,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::NotNcz => "dosya NCZ değil",
            Error::Truncated => "NCZ dosyası eksik ya da bozuk",
        })
    }
}
impl std::error::Error for Error {}

/// NCZ imzası: 01 78 00 00 00.
pub fn is_ncz(b: &[u8]) -> bool {
    b.starts_with(&[1, 0x78, 0, 0, 0])
}

/// Belgeye okur. `bytes` belleğe eşlenmiş dosya olabilir.
pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    let mut b = pegax_dxf::Builder::default();
    let unread = write_dxf(bytes, &mut b)?;
    let mut doc = b.finish();
    doc.unread = unread;
    Ok(doc)
}

/// DXF kayıtları olarak yazar. Dönüş: türü okunmadığı için atlanan nesne sayısı.
pub fn write_dxf(bytes: &[u8], out: &mut impl Sink) -> Result<usize, Error> {
    if !is_ncz(bytes) {
        return Err(Error::NotNcz);
    }
    if bytes.len() < 0x60 || bytes[5..9] != (bytes.len() as u32).to_le_bytes() {
        return Err(Error::Truncated);
    }
    Ok(read::Reader::new(bytes, out).run())
}
