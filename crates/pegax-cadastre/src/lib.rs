//! Kadastro ve imar hesapları. Alanlar m², koordinatlar (sağa, yukarı) metredir; arayüzden ve çizimden bağımsızdır.

pub mod arrange;
pub mod faces;
pub mod limits;
pub mod polygon;
pub mod split;

pub type P2 = [f64; 2];
pub use polygon::{overlay, Op, Shape};
