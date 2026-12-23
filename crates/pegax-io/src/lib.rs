//! Çizim dosyası açma: biçim dosyanın imzasından tanınır (uzantıya bakılmaz), dosya belleğe eşlenir.

use pegax_model::Document;
use std::io::Write;
use std::path::{Path, PathBuf};

pub use pegax_dwg::write::{Error as SaveError, Summary};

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

/// DWG R2000 olarak kaydeder. Önce yanına geçici dosya yazılır, bitince yerine konur: kayıt yarıda kalırsa (disk dolu,
/// elektrik) eski dosya bozulmaz.
pub fn save_dwg(path: &Path, doc: &Document) -> Result<Summary, SaveError> {
    // bağlantı ise kendisi değil gösterdiği dosya değişir
    let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let name = path.file_name().ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    let mut hidden = std::ffi::OsString::from(".");
    hidden.push(name);
    hidden.push(format!(".{}.tmp", std::process::id()));
    let tmp = Temp(path.with_file_name(hidden));
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create_new(&tmp.0)?);
    let summary = pegax_dwg::write::write(doc, &pegax_dwg::write::Stamp::now(), &mut out)?;
    out.flush()?;
    out.get_ref().sync_all()?;
    drop(out);
    if let Ok(m) = std::fs::metadata(&path) {
        if m.permissions().readonly() {
            return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied).into());
        }
        std::fs::set_permissions(&tmp.0, m.permissions())?;
    }
    std::fs::rename(&tmp.0, &path)?;
    Ok(summary)
}

/// Yerine konamayan geçici dosya silinir.
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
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
    fn saving_replaces_the_file_only_when_complete() {
        let dir = std::env::temp_dir().join(format!("pegax-kayit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("çizim.dwg");
        std::fs::write(&path, "eski").unwrap();
        let mut doc = read(b"0\nSECTION\n2\nENTITIES\n0\nPOINT\n8\nYOL\n10\n1.5\n20\n2\n0\nMLINE\n0\nEOF\n").unwrap();
        assert_eq!(save_dwg(&path, &doc).unwrap(), Summary { written: 1, dropped: 1 });
        let back = read_file(&path).unwrap();
        assert_eq!((back.entities.len(), &back.entities.get(0).f()[..2]), (1, &[1.5, 2.0][..]));
        doc.unread = 3;
        assert_eq!(save_dwg(&path, &doc).unwrap().dropped, 4);

        // klasör dosyanın yerine geçemez: hata döner, geçici dosya kalmaz
        std::fs::create_dir_all(dir.join("dolu.dwg/x")).unwrap();
        assert!(matches!(save_dwg(&dir.join("dolu.dwg"), &doc), Err(SaveError::Io(_))));
        assert!(matches!(save_dwg(&dir.join("yok/a.dwg"), &doc), Err(SaveError::Io(_))));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn format_comes_from_the_signature() {
        assert!(matches!(read(b"AC1009..."), Err(Error::Dwg(pegax_dwg::Error::Unsupported(v))) if v == "R11/R12"));
        assert!(matches!(read(b""), Err(Error::Dxf(pegax_dxf::Error::NotDxf))));
        assert_eq!(read(b"0\nSECTION\n2\nENTITIES\n0\nPOINT\n8\n0\n0\nEOF\n").unwrap().entities.len(), 1);
    }
}
