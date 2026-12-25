//! Temel düzlem geometrisi. Şartname: `kaynak/kotlin/DxfParser.kt` (Tf, HatchGeo, XClip) ve `Triangulate.kt`.

pub mod affine;
pub mod arc;
pub mod clip;
pub mod math;
pub mod nurbs;
pub mod predicates;
pub mod triangulate;

pub use affine::Affine;
pub use nurbs::Nurbs;
