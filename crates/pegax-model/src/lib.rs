//! Belge modeli.
//!
//! İki katman vardır:
//! - [`Document`]: gerçek veri. Nesneler f64 koordinatla, sütun düzeninde (SoA) tutulur ([`EntityTable`]).
//! - [`Drawing`]: belgeden türetilen ekran verisi ([`tessellate`]). Bloklar açılmış, yaylar parçalanmış, katman+renk
//!   kovalarında yerel f32 koordinat. Hiçbir hesap bu veriden yapılmaz.
//!
//! Davranış şartnamesi: `kaynak/kotlin/DxfParser.kt`.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod codec;
pub mod color;
pub mod document;
pub mod drawing;
pub mod entity;
pub mod export;
pub mod hatch;
pub mod mtext;
pub mod tessellate;
pub mod text;
pub mod wire;

pub use document::{
    curve_data, Block, Damage, Document, EntRef, EntityTable, Kind, Layer, LayerState, LineType, LineTypeElement, LineTypeRecord, NameId,
    TextStyle,
};
pub use drawing::Drawing;
pub use entity::Entity;
pub use tessellate::{tessellate, tessellate_some};
