//! Ölçekli pafta ve PDF çıktısı: plan (tek pafta, bölünmüş paftalar, yol boyunca), boy kesit ve en kesitler. Kâğıt ölçüleri mm.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod font;
pub mod index;
pub mod layout;
pub mod pdf;
pub mod plan;
pub mod report;
pub mod section;
pub mod sheet;
pub mod template;
pub mod text;

pub use layout::{Layout, Port, Setup, Tile, View as PortView};
pub use plan::{Fault, Layered, Sheet};
pub use sheet::{Paper, Pen, Settings, Split, Tone, Words};
pub use template::Template;
