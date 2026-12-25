//! DWG R2000 (AC1015) yazma: AutoCAD 2000 ve sonrası ile DWG okuyan bütün programlar açar.
//! Şartname: `kaynak/kotlin/DwgWriter2000.kt`; çıktı onunla bayt bayt aynıdır.
//!
//! Korunanlar: katmanlar (renk, çizgi tipi, kalınlık), yazı stilleri, çizgi tipleri, kullanılan bloklar ve
//! öznitelikler, XCLIP, yazı hizaları, MTEXT, taramalar, çoklu çizgi genişliği ve yayları.
//! Çizim iki kez bellekte durmaz: nesne belgeden çevrilip hemen kodlanır, kodlanmış nesneler tek tampondadır.

pub(crate) mod bits;
mod file;
mod objects;

use pegax_model::export::Model;
use pegax_model::Document;
use std::hash::{BuildHasher, Hasher, RandomState};
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// Dosya 2 GB sınırını aşıyor.
    TooLarge,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => e.fmt(f),
            Error::TooLarge => f.write_str("çizim DWG 2000'in 2 GB sınırını aşıyor"),
        }
    }
}
impl std::error::Error for Error {}
impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// Dosyanın her kayıtta değişen bilgileri.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    /// (Jülyen günü, gün içi milisaniye): başlıkta, yardımcı başlıkta, boş alan bölümünde
    pub times: [[i32; 2]; 3],
    /// parmak izi ve sürüm kimliği: "{XXXXXXXX-…}"
    pub guids: [String; 2],
}

impl Stamp {
    pub fn now() -> Self {
        let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()) as i64;
        const DAY: i64 = 86_400_000;
        let time = [(ms / DAY + 2_440_588) as i32, (ms % DAY) as i32];
        Stamp { times: [time; 3], guids: [guid(), guid()] }
    }
}

/// Rastgele UUID (sürüm 4); kaynak: işletim sisteminin tohumladığı `RandomState`.
fn guid() -> String {
    let r = || RandomState::new().build_hasher().finish();
    let (a, b) = (r() & !0xF000 | 0x4000, r() & !(3 << 62) | 1 << 63);
    format!("{{{:08X}-{:04X}-{:04X}-{:04X}-{:012X}}}", a >> 32, a >> 16 & 0xFFFF, a & 0xFFFF, b >> 48, b & 0xFFFF_FFFF_FFFF)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    /// model alanına ve bloklara yazılan nesne
    pub written: usize,
    /// yazılmayan nesne: kâğıt alanı ve DWG 2000 karşılığı üretilmeyen türler
    pub dropped: usize,
}

/// Belgeyi DWG R2000 olarak yazar.
pub fn write(doc: &Document, stamp: &Stamp, out: &mut impl Write) -> Result<Summary, Error> {
    let model = Model::new(doc);
    let b = model.bounds();
    let ok = b[0] <= b[2] && b.iter().all(|v| v.is_finite());
    let ext = if ok { b } else { [0.0; 4] };
    let height = (b[3] - b[1]).max((b[2] - b[0]) / 1.34) * 1.08;
    let view = if ok { [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0, height.max(1.0)] } else { [0.0, 0.0, 1000.0] };
    let w = objects::Writer::run(&model, &ext, view);
    file::assemble(&w.objects, &ext, if doc.reduced { 1.0 } else { doc.linetype_scale }, stamp, out)?;
    Ok(Summary { written: w.written, dropped: model.dropped() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guids_are_version_4() {
        let g = guid();
        assert_eq!(g.len(), 38);
        assert_eq!(&g[15..16], "4");
        assert!("89AB".contains(&g[20..21]) && g != guid());
    }
}
