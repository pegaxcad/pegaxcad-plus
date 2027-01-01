//! Çizim dosyası açma: biçim dosyanın imzasından tanınır (uzantıya bakılmaz), dosya belleğe eşlenir.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod exchange;

use pegax_model::Document;
use std::io::Write;
use std::path::{Path, PathBuf};

/// Kaydetme biçimi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    /// AutoCAD 2000 DWG
    Dwg,
    /// Netcad
    Ncz,
    /// AutoCAD 2000 DXF
    Dxf,
}

impl Format {
    /// Dosya adının uzantısından; tanınmıyorsa DWG.
    pub fn of(path: &Path) -> Self {
        match path.extension() {
            Some(e) if e.eq_ignore_ascii_case("ncz") => Format::Ncz,
            Some(e) if e.eq_ignore_ascii_case("dxf") => Format::Dxf,
            _ => Format::Dwg,
        }
    }
}

#[derive(Debug)]
pub enum SaveError {
    Io(std::io::Error),
    /// Dosya biçimin 2 GB sınırını aşıyor.
    TooLarge,
    /// Kullanılan katman sayısı NCZ'nin sınırını ([`pegax_ncz::write::MAX_LAYERS`]) aşıyor.
    TooManyLayers(usize),
}

impl From<std::io::Error> for SaveError {
    fn from(e: std::io::Error) -> Self {
        SaveError::Io(e)
    }
}
impl From<pegax_dwg::write::Error> for SaveError {
    fn from(e: pegax_dwg::write::Error) -> Self {
        match e {
            pegax_dwg::write::Error::Io(e) => SaveError::Io(e),
            pegax_dwg::write::Error::TooLarge => SaveError::TooLarge,
        }
    }
}
impl From<pegax_ncz::write::Error> for SaveError {
    fn from(e: pegax_ncz::write::Error) -> Self {
        match e {
            pegax_ncz::write::Error::Io(e) => SaveError::Io(e),
            pegax_ncz::write::Error::TooLarge => SaveError::TooLarge,
            pegax_ncz::write::Error::TooManyLayers(n) => SaveError::TooManyLayers(n),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    pub written: usize,
    /// yazılmayan nesne: kâğıt alanı ve seçilen biçimde karşılığı üretilmeyen türler
    pub dropped: usize,
    /// deseni açılamayacak kadar sık olduğu için yalnız sınırı yazılan tarama (NCZ)
    pub outlined: usize,
}

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    Dxf(pegax_dxf::Error),
    Dwg(pegax_dwg::Error),
    Ncz(pegax_ncz::Error),
    LandXml(pegax_landxml::Error),
    Exchange(pegax_exchange::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "dosya okunamadı: {e}"),
            Error::Dxf(e) => e.fmt(f),
            Error::Dwg(e) => e.fmt(f),
            Error::Ncz(e) => e.fmt(f),
            Error::LandXml(e) => e.fmt(f),
            Error::Exchange(e) => e.fmt(f),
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
    with_bytes(path, |b| read_named(path, b))?
}

/// LandXML dosyasındaki güzergâhlar ([`pegax_landxml::LandXml::routes`]).
pub fn routes(path: &Path) -> Result<Vec<pegax_landxml::Route>, Error> {
    with_bytes(path, |b| pegax_landxml::read(b).map(|x| x.routes()).map_err(Error::LandXml))?
}

/// Dosya denetimi: [`read_file`] gibi, ayrıca DWG nesnelerinin sağlaması tek tek bakılır.
pub fn check_file(path: &Path) -> Result<Document, Error> {
    with_bytes(path, |b| if pegax_dwg::is_dwg(b) { pegax_dwg::recover(b, true).map_err(Error::Dwg) } else { read_named(path, b) })?
}
/// Büyük DWG açılırken gösterilecek seyrek görüntü ([`pegax_dwg::glimpse`]); öteki biçimlerde ve küçük çizimde yok.
pub fn glimpse(path: &Path) -> Option<Document> {
    const MOST: usize = 40_000;
    with_bytes(path, |b| pegax_dwg::glimpse(b, MOST).ok().flatten()).ok()?
}
/// Hasarı, açılınca gösterilecek nota yazar.
fn told(mut doc: Document) -> Document {
    if let Some(d) = doc.damage {
        doc.notes.push(pegax_model::document::Note { code: "damaged", args: vec![d.objects.to_string(), d.missing.to_string()] });
    }
    doc
}

/// Bozuk DWG ve NCZ'den okunabilen kadarı okunur; eksiği [`Document::damage`]'dadır.
pub fn read(bytes: &[u8]) -> Result<Document, Error> {
    if pegax_dwg::is_dwg(bytes) {
        pegax_dwg::recover(bytes, false).map(told).map_err(Error::Dwg)
    } else if pegax_ncz::is_ncz(bytes) {
        pegax_ncz::recover(bytes).map(told).map_err(Error::Ncz)
    } else if pegax_landxml::is_landxml(bytes) {
        pegax_landxml::read(bytes).map(|x| x.document()).map_err(Error::LandXml)
    } else if let Some(c) = pegax_exchange::read(bytes) {
        c.map(|c| exchange::document(&c)).map_err(Error::Exchange)
    } else {
        pegax_dxf::read(bytes).map_err(Error::Dxf)
    }
}

/// [`read`] gibi; Shapefile'ın yanındaki `.dbf`, `.prj` ve `.cpg` de okunur.
pub fn read_named(path: &Path, bytes: &[u8]) -> Result<Document, Error> {
    if pegax_exchange::shp::is_shp(bytes) {
        return collection(path, bytes).map(|c| exchange::document(&c)).map_err(Error::Exchange);
    }
    read(bytes)
}

/// Alışveriş dosyasının ([`pegax_exchange`]) nesneleri.
pub fn collection(path: &Path, bytes: &[u8]) -> Result<pegax_exchange::Collection, pegax_exchange::Error> {
    if !pegax_exchange::shp::is_shp(bytes) {
        return pegax_exchange::read(bytes).unwrap_or(Err(pegax_exchange::Error::Broken));
    }
    // uzantının yazılışı dosyadan dosyaya değişir
    let side = |ext: &str| [ext.to_owned(), ext.to_uppercase()].iter().find_map(|e| std::fs::read(path.with_extension(e)).ok());
    let text = |ext: &str| side(ext).map(|b| String::from_utf8_lossy(&b).into_owned());
    let name = path.file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
    pegax_exchange::shp::read(bytes, &pegax_exchange::shp::Parts { dbf: side("dbf"), prj: text("prj"), cpg: text("cpg"), name })
}

/// Dosyayı `f`'in yazdığıyla değiştirir. Önce yanına geçici dosya yazılır, bitince yerine konur: kayıt yarıda kalırsa (disk dolu,
/// elektrik) eski dosya bozulmaz.
pub fn replace<T, E: From<std::io::Error>>(
    path: &Path,
    f: impl FnOnce(&mut std::io::BufWriter<std::fs::File>) -> Result<T, E>,
) -> Result<T, E> {
    // bağlantı ise kendisi değil gösterdiği dosya değişir
    let path = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    let name = path.file_name().ok_or_else(|| std::io::Error::from(std::io::ErrorKind::InvalidInput))?;
    let mut hidden = std::ffi::OsString::from(".");
    hidden.push(name);
    hidden.push(format!(".{}.tmp", std::process::id()));
    let tmp = Temp(path.with_file_name(hidden));
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create_new(&tmp.0)?);
    let done = f(&mut out)?;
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
    Ok(done)
}

/// Çizimi [`Format::of`] biçiminde kaydeder ([`replace`] ile).
pub fn save(path: &Path, doc: &Document) -> Result<Summary, SaveError> {
    replace(path, |out| match Format::of(path) {
        Format::Dwg => {
            let s = pegax_dwg::write::write(doc, &pegax_dwg::write::Stamp::now(), out)?;
            Ok(Summary { written: s.written, dropped: s.dropped, outlined: 0 })
        }
        Format::Dxf => {
            let s = pegax_dxf::write::write(doc, out)?;
            Ok(Summary { written: s.written, dropped: s.dropped, outlined: 0 })
        }
        Format::Ncz => {
            let s = pegax_ncz::write::write(doc, out)?;
            Ok(Summary { written: s.written, dropped: s.dropped, outlined: s.outlined })
        }
    })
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
        assert_eq!(save(&path, &doc).unwrap(), Summary { written: 1, dropped: 1, outlined: 0 });
        let back = read_file(&path).unwrap();
        assert_eq!((back.entities.len(), &back.entities.get(0).f()[..2]), (1, &[1.5, 2.0][..]));
        // uzantı biçimi seçer
        let ncz = dir.join("çizim.NCZ");
        assert_eq!(save(&ncz, &doc).unwrap(), Summary { written: 1, dropped: 1, outlined: 0 });
        assert!(pegax_ncz::is_ncz(&std::fs::read(&ncz).unwrap()));
        assert_eq!(read_file(&ncz).unwrap().entities.get(0).f()[..2], [1.5, 2.0]);
        std::fs::remove_file(&ncz).unwrap();
        doc.unread = 3;
        assert_eq!(save(&path, &doc).unwrap().dropped, 4);

        // klasör dosyanın yerine geçemez: hata döner, geçici dosya kalmaz
        std::fs::create_dir_all(dir.join("dolu.dwg/x")).unwrap();
        assert!(matches!(save(&dir.join("dolu.dwg"), &doc), Err(SaveError::Io(_))));
        assert!(matches!(save(&dir.join("yok/a.dwg"), &doc), Err(SaveError::Io(_))));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn format_comes_from_the_signature() {
        assert!(matches!(read(b"AC1009..."), Err(Error::Dwg(pegax_dwg::Error::Unsupported(v))) if v == "R11/R12"));
        assert!(matches!(read(b""), Err(Error::Dxf(pegax_dxf::Error::NotDxf))));
        assert!(matches!(read(b"<?xml version='1.0'?><LandXML>"), Err(Error::LandXml(pegax_landxml::Error::Truncated))));
        assert_eq!(read(b"0\nSECTION\n2\nENTITIES\n0\nPOINT\n8\n0\n0\nEOF\n").unwrap().entities.len(), 1);
    }
}
