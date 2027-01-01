//! Temel düzlem geometrisi. Şartname: `kaynak/kotlin/DxfParser.kt` (Tf, HatchGeo, XClip) ve `Triangulate.kt`.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod affine;
pub mod arc;
pub mod clip;
pub mod math;
pub mod nurbs;
pub mod predicates;
pub mod triangulate;

pub use affine::Affine;
pub use nurbs::Nurbs;
