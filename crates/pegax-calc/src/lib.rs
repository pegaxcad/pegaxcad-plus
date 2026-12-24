//! Yol tasarımı ve toprak işleri.
//!
//! - [`standard`]: KGM Karayolu Tasarım El Kitabı değerleri; [`check`]: geometri kuralları (şartname `kaynak/kotlin/RoadStd.kt`,
//!   `RoadCheck.kt`)
//! - [`alignment`]: yatay güzergâh (aliyman, klotoid, daire); [`profile`]: kırmızı çizgi (eğim, parabol)
//! - [`road`]: ayarlardan yol; dever, genişletme, en kesit; [`earthwork`]: alan, hacim, kütle
//!
//! - [`pavement`]: üstyapı metrajı; [`junction`]: eş düzey ve dönel kavşak
//! - [`station`]: istasyon eşitliği; [`sight`]: arazide ve tasarlanan yüzeyde görüş mesafesi
//!
//! Uzunluklar m, istasyonlar yatay eksen boyunca. En kesitte uzaklık eksenden: sol −, sağ +.

pub mod alignment;
pub mod check;
pub mod earthwork;
pub mod junction;
pub mod pavement;
pub mod profile;
pub mod road;
pub mod sight;
pub mod standard;
pub mod station;
