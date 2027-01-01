//! Ölçü ve nokta işleri: nokta listeleri, ölçü defteri ve Leica GSI, kutupsal hesap, poligon, en küçük kareler ağ dengelemesi,
//! iki boyutlu dönüşüm. Koordinat [sağa (doğu), yukarı (kuzey)] m; açı radyan, kuzeyden saat yönünde.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod batch;
pub mod book;
pub mod gsi;
pub mod lsq;
pub mod net;
pub mod points;
pub mod solve;
pub mod transform;
pub mod traverse;

pub use book::{Angle, Book};
pub use points::{Column, Format, Listed};
pub use solve::{Settings, Solution};

use pegax_geom::math::{atan2, hypot};
use std::f64::consts::{PI, TAU};

pub type P2 = [f64; 2];
/// Yer yarıçapı, m (GRS80 ortalaması).
pub const EARTH: f64 = 6_371_000.0;
pub const GON: f64 = PI / 200.0;

pub fn distance(a: P2, b: P2) -> f64 {
    hypot(b[0] - a[0], b[1] - a[1])
}
/// `a`'dan `b`'ye semt, [0, 2π).
pub fn azimuth(a: P2, b: P2) -> f64 {
    atan2(b[0] - a[0], b[1] - a[1]).rem_euclid(TAU)
}
/// (−π, π]
pub fn wrap(a: f64) -> f64 {
    let r = a.rem_euclid(TAU);
    if r > PI {
        r - TAU
    } else {
        r
    }
}
/// Açıların dairesel ortalaması.
pub fn mean_angle(a: &[f64]) -> f64 {
    let first = a[0];
    (first + a.iter().map(|v| wrap(v - first)).sum::<f64>() / a.len() as f64).rem_euclid(TAU)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Encoding {
    Utf8,
    Windows1254,
}
/// Dosyanın kodlaması: UTF-8 olarak okunabiliyorsa o, değilse Windows Türkçe.
pub fn encoding(bytes: &[u8]) -> Encoding {
    if std::str::from_utf8(bytes).is_ok() {
        Encoding::Utf8
    } else {
        Encoding::Windows1254
    }
}
/// Seçilen kodlamayla; seçilmezse tahminle.
pub fn decode_as(bytes: &[u8], e: Option<Encoding>) -> String {
    let e = match e.unwrap_or_else(|| encoding(bytes)) {
        Encoding::Utf8 => encoding_rs::UTF_8,
        Encoding::Windows1254 => encoding_rs::WINDOWS_1254,
    };
    e.decode(bytes).0.into_owned()
}
/// Dosyadaki metin: UTF-8, değilse Windows Türkçe (CP1254).
pub fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.trim_start_matches('\u{feff}').to_owned(),
        Err(_) => encoding_rs::WINDOWS_1254.decode(bytes).0.into_owned(),
    }
}
/// Ondalık ayracı nokta ya da virgül olan sayı.
pub fn number(s: &str) -> Option<f64> {
    let s = s.trim();
    // "inf", "nan" ve üslü yazım ölçü değildir
    let plain = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit() || b"+-.,".contains(&b));
    let s = if s.contains('.') { s.to_owned() } else { s.replacen(',', ".", 1) };
    plain.then(|| s.parse::<f64>().ok()).flatten()
}
