//! Altyapı şebekesi hesabı: serbest yüzeyli (atıksu, yağmur suyu) ve basınçlı (içme suyu).
//! Şebeke çizge olarak verilir; çizim ve arazi bağı `pegax_project::utility`'dedir. Birimler m, m³/s, dakika.
//!
//! "Ek-1", 6.1.2017 tarihli Atıksu Toplama ve Uzaklaştırma Sistemleri Hakkında Yönetmelik'in teknik ekidir (madde numaraları oradandır).
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod flow;
pub mod gravity;
pub mod pressure;
mod sparse;
