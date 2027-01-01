//! Yol tasarımı ve toprak işleri.
//!
//! - [`standard`]: KGM Karayolu Tasarım El Kitabı değerleri; [`check`]: geometri kuralları (şartname `kaynak/kotlin/RoadStd.kt`,
//!   `RoadCheck.kt`)
//! - [`alignment`]: yatay güzergâh (aliyman, klotoid, daire); [`profile`]: kırmızı çizgi (eğim, parabol)
//! - [`road`]: ayarlardan yol; dever, genişletme, en kesit; [`earthwork`]: alan, hacim, kütle
//!
//! - [`pavement`]: üstyapı metrajı; [`junction`]: eş düzey ve dönel kavşak
//! - [`station`]: istasyon eşitliği; [`sight`]: arazide ve tasarlanan yüzeyde görüş mesafesi
//! - [`slope`]: şev kuralları ve istinat duvarı; [`trace`]: sıfır çizgisi, ölçüden eksen, noktadan geçen kurp
//! - [`pit`]: temel kazısı; [`grading`]: platformlu arazi düzenleme ve toprak taşıma; [`raster`]: ikisinin ızgarası
//!
//! Uzunluklar m, istasyonlar yatay eksen boyunca. En kesitte uzaklık eksenden: sol −, sağ +.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod alignment;
pub mod bands;
pub mod check;
pub mod dig;
pub mod earthwork;
pub mod grading;
pub mod junction;
pub mod pavement;
pub mod pit;
pub mod profile;
pub mod raster;
pub mod road;
pub mod sight;
pub mod slope;
pub mod splice;
pub mod stake;
pub mod standard;
pub mod station;
pub mod trace;
