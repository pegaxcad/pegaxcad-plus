//! Üçgen arazi modeli. Şimdilik yalnız okuma sırasındaki toplama (köşe birleştirme) çevrildi; nokta bulma, kot,
//! eğim ve analizler Aşama 7'de. Şartname: `kaynak/kotlin/TinModel.kt`.

use std::collections::HashMap;

/// Bellek sınırı: 2 milyon üçgen.
pub const MAX_TRIANGLES: usize = 2_000_000;

/// Ortak köşeli bağlantılı yüzey. x, y başlangıca (`origin`) göre; kot gerçek değer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TinModel {
    pub origin: [f64; 2],
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
    /// üçgen köşe indisleri (3'er)
    pub tri: Vec<u32>,
    /// üçgenin kaynak katmanı
    pub tri_layer: Vec<u32>,
}

/// Üçgen sınırı aşıldı; toplama durdurulmalı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooManyTriangles;

/// Okuma sırasında üçgenleri toplar; köşeler milimetre hassasiyetinde birleştirilir.
#[derive(Default)]
pub struct Builder {
    m: TinModel,
    started: bool,
    idx: HashMap<i64, u32>,
}

/// Java `Math.round`: en yakın tam sayı, yarımlar yukarı.
fn java_round(x: f64) -> i64 {
    let f = x.floor();
    (if x - f >= 0.5 { f + 1.0 } else { f }) as i64
}

impl Builder {
    fn vertex(&mut self, p: [f64; 3]) -> u32 {
        if !self.started {
            self.m.origin = [p[0].floor(), p[1].floor()];
            self.started = true;
        }
        let (lx, ly) = (p[0] - self.m.origin[0], p[1] - self.m.origin[1]);
        // anahtar kotu da içerir: aynı X/Y'de farklı kotlu iki yüzey (mevcut zemin + proje) birbirini ezmesin
        let key = ((java_round(lx * 1000.0) << 32) ^ (java_round(ly * 1000.0) & 0xffff_ffff))
            .wrapping_mul(31)
            .wrapping_add(java_round(p[2] * 1000.0));
        let next = self.m.x.len() as u32;
        let i = *self.idx.entry(key).or_insert(next);
        if i == next {
            self.m.x.push(lx);
            self.m.y.push(ly);
            self.m.z.push(p[2]);
        }
        i
    }

    /// Üçgen ekler (dünya koordinatı + kot). Dejenere (sıfır alanlı) üçgenler atlanır.
    pub fn add(&mut self, p: [[f64; 3]; 3], layer: u32) -> Result<(), TooManyTriangles> {
        if !p.iter().flatten().all(|v| v.is_finite()) {
            return Ok(());
        }
        let (a, b, c) = (self.vertex(p[0]), self.vertex(p[1]), self.vertex(p[2]));
        if a == b || b == c || a == c {
            return Ok(());
        }
        let (x, y) = (&self.m.x, &self.m.y);
        let (a_, b_, c_) = (a as usize, b as usize, c as usize);
        let ar = (x[b_] - x[a_]) * (y[c_] - y[a_]) - (x[c_] - x[a_]) * (y[b_] - y[a_]);
        if ar.abs() < 1e-9 {
            return Ok(());
        }
        self.m.tri.extend([a, b, c]);
        self.m.tri_layer.push(layer);
        if self.m.tri_layer.len() > MAX_TRIANGLES {
            return Err(TooManyTriangles);
        }
        Ok(())
    }

    /// Model; üçgen yoksa ya da bütün kotlar sıfırsa (düz yüzey, arazi değil) `None`.
    pub fn build(self) -> Option<TinModel> {
        if self.m.tri.is_empty() || self.m.z.iter().all(|z| z.abs() <= 1e-9) {
            return None;
        }
        Some(self.m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_vertices_are_merged_within_a_millimetre() {
        let mut b = Builder::default();
        b.add([[100.2, 50.0, 1.0], [110.0, 50.0, 2.0], [100.0, 60.0, 3.0]], 0).unwrap();
        b.add([[110.0002, 50.0, 2.0], [110.0, 60.0, 4.0], [100.0, 60.0, 3.0]], 1).unwrap();
        let m = b.build().unwrap();
        assert_eq!(m.origin, [100.0, 50.0]);
        assert_eq!(m.x.len(), 4);
        assert_eq!(m.tri, [0, 1, 2, 1, 3, 2]);
    }

    #[test]
    fn same_xy_different_z_stay_separate_and_flat_zero_is_not_terrain() {
        let t = |z| [[0.0, 0.0, z], [1.0, 0.0, z], [0.0, 1.0, z]];
        let mut b = Builder::default();
        b.add(t(0.0), 0).unwrap();
        assert!(b.build().is_none());
        let mut b = Builder::default();
        b.add(t(0.0), 0).unwrap();
        b.add(t(5.0), 0).unwrap();
        assert_eq!(b.build().unwrap().x.len(), 6);
    }

    #[test]
    fn java_round_halves_up() {
        assert_eq!((java_round(-2.5), java_round(2.5), java_round(0.49999999999999994)), (-2, 3, 0));
    }
}
