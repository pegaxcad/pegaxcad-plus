//! Üçgen arazi modeli (TIN).
//!
//! - [`TinModel`]: okuma sırasında toplanan, ortak köşeli yüzey ([`Builder`])
//! - [`Tin`]: arama ızgarası kurulmuş model; nokta bulma, kot, eğim. Hesaplar [`analysis`]'te.
//! - [`prism`]: kesin hacim ve en kesit yöntemi
//! - [`delaunay`], [`surface`]: noktalardan yüzey, kırıklık hatları, kalite denetimi ve düzeltme
//!
//! Şartname: `kaynak/kotlin/TinModel.kt`, `TinAnalysis.kt`, `SurfaceCore.kt`.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

pub mod analysis;
pub mod delaunay;
pub mod prism;
pub mod repair;
pub mod shape;
pub mod surface;

use pegax_geom::math::{atan2, to_degrees};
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
pub fn java_round(x: f64) -> i64 {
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

/// Arama ızgarası kurulmuş model. Koordinat alan işlevler dünya değeri ister.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tin {
    pub m: TinModel,
    /// kutu (dünya): x, y, kot
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// ızgaranın köşesi (yerel) ve hücre boyu
    g0: [f64; 2],
    cell: f64,
    gw: i32,
    gh: i32,
    /// hücrenin [`cell_tris`](Self::cell_tris) içindeki başlangıcı (hücre sayısı + 1)
    cell_start: Vec<u32>,
    cell_tris: Vec<u32>,
}

impl Tin {
    pub fn new(m: TinModel) -> Tin {
        let range = |v: &[f64]| v.iter().fold((f64::MAX, -f64::MAX), |(a, b), v| (a.min(*v), b.max(*v)));
        let ((x0, x1), (y0, y1), (z0, z1)) = (range(&m.x), range(&m.y), range(&m.z));
        // hücre boyu: ortalama hücrede ~2 üçgen
        let area = ((x1 - x0) * (y1 - y0)).max(1e-6);
        let cell = (area / (m.triangle_count() / 2).max(1) as f64).sqrt().max(1e-3);
        let size = |d: f64| ((d / cell) as i32).clamp(0, 4095) + 1;
        let mut t = Tin {
            min: [x0 + m.origin[0], y0 + m.origin[1], z0],
            max: [x1 + m.origin[0], y1 + m.origin[1], z1],
            g0: [x0, y0],
            cell,
            gw: size(x1 - x0),
            gh: size(y1 - y0),
            cell_start: vec![],
            cell_tris: vec![],
            m,
        };
        let cells = (t.gw * t.gh) as usize;
        let mut start = vec![0u32; cells + 1];
        for k in 0..t.m.triangle_count() {
            t.span(k, |c| start[c + 1] += 1);
        }
        for c in 0..cells {
            start[c + 1] += start[c];
        }
        let mut fill = start.clone();
        let mut tris = vec![0u32; start[cells] as usize];
        for k in 0..t.m.triangle_count() {
            t.span(k, |c| {
                tris[fill[c] as usize] = k as u32;
                fill[c] += 1;
            });
        }
        (t.cell_start, t.cell_tris) = (start, tris);
        t
    }

    /// Üçgenin kutusunun değdiği hücreler.
    fn span(&self, k: usize, mut f: impl FnMut(usize)) {
        let [a, b, c] = self.m.corners(k);
        let r = |v: &[f64], g0: f64, n: i32| {
            let at = |x: f64| (((x - g0) / self.cell) as i32).clamp(0, n - 1);
            at(v[a].min(v[b].min(v[c])))..=at(v[a].max(v[b].max(v[c])))
        };
        for cy in r(&self.m.y, self.g0[1], self.gh) {
            for cx in r(&self.m.x, self.g0[0], self.gw) {
                f((cy * self.gw + cx) as usize);
            }
        }
    }

    /// Üçgenleri `old`'dakiyle bit bit aynı ve aynı sırada olan arama hücreleri: oradaki her yerin kotu da aynıdır. Izgaralar farklıysa
    /// `None`.
    fn same_cells(&self, old: &Tin) -> Option<Vec<bool>> {
        let bits = |v: [f64; 2]| v.map(f64::to_bits);
        let layout = |t: &Tin| (bits(t.m.origin), bits(t.g0), t.cell.to_bits(), t.gw, t.gh);
        if layout(self) != layout(old) {
            return None;
        }
        let list = |t: &Tin, c: usize| t.cell_start[c] as usize..t.cell_start[c + 1] as usize;
        let same = |a: u32, b: u32| {
            let (p, q) = (self.m.corners(a as usize), old.m.corners(b as usize));
            (0..3).all(|k| {
                let of = |t: &Tin, v: usize| [t.m.x[v], t.m.y[v], t.m.z[v]].map(f64::to_bits);
                of(self, p[k]) == of(old, q[k])
            })
        };
        let cells = 0..(self.gw * self.gh) as usize;
        Some(
            cells
                .map(|c| {
                    let (a, b) = (&self.cell_tris[list(self, c)], &old.cell_tris[list(old, c)]);
                    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(*a, *b))
                })
                .collect(),
        )
    }
    /// Noktanın arama hücresi.
    fn cell_of(&self, x: f64, y: f64) -> Option<usize> {
        let at = |v: f64, k: usize, n: i32| {
            Some(((v - self.m.origin[k] - self.g0[k]) / self.cell).floor() as i32).filter(|c| (0..n).contains(c))
        };
        Some((at(y, 1, self.gh)? * self.gw + at(x, 0, self.gw)?) as usize)
    }

    /// Kutusu, yerel `[x0, y0, x1, y1]` kutusuna yakın üçgenler; her biri bir kez.
    pub(crate) fn within(&self, b: [f64; 4], out: &mut Vec<u32>) {
        out.clear();
        let at = |v: f64, k: usize, n: i32| ((v - self.g0[k]) / self.cell).floor().clamp(-1.0, n as f64) as i32;
        for cy in at(b[1], 1, self.gh).max(0)..=at(b[3], 1, self.gh).min(self.gh - 1) {
            for cx in at(b[0], 0, self.gw).max(0)..=at(b[2], 0, self.gw).min(self.gw - 1) {
                let c = (cy * self.gw + cx) as usize;
                out.extend_from_slice(&self.cell_tris[self.cell_start[c] as usize..self.cell_start[c + 1] as usize]);
            }
        }
        out.sort_unstable();
        out.dedup();
    }

    /// Noktayı içeren ilk üçgen ve kotu (düzlemsel enterpolasyon).
    fn hit(&self, x: f64, y: f64) -> Option<(usize, f64)> {
        let (lx, ly) = (x - self.m.origin[0], y - self.m.origin[1]);
        let c = self.cell_of(x, y)?;
        self.cell_tris[self.cell_start[c] as usize..self.cell_start[c + 1] as usize].iter().find_map(|&k| {
            let w = self.bary(k as usize, lx, ly)?;
            let [a, b, c] = self.m.corners(k as usize);
            Some((k as usize, w[0] * self.m.z[a] + w[1] * self.m.z[b] + w[2] * self.m.z[c]))
        })
    }
    pub fn triangle_at(&self, x: f64, y: f64) -> Option<usize> {
        self.hit(x, y).map(|h| h.0)
    }
    /// Model kotu; model dışında NaN.
    pub fn z_at(&self, x: f64, y: f64) -> f64 {
        self.hit(x, y).map_or(f64::NAN, |h| h.1)
    }

    fn bary(&self, k: usize, x: f64, y: f64) -> Option<[f64; 3]> {
        let [a, b, c] = self.m.corners(k);
        let (vx, vy) = (&self.m.x, &self.m.y);
        let (x1, y1, x2, y2, x3, y3) = (vx[a], vy[a], vx[b], vy[b], vx[c], vy[c]);
        let det = (y2 - y3) * (x1 - x3) + (x3 - x2) * (y1 - y3);
        if det.abs() < 1e-12 {
            return None;
        }
        let l1 = ((y2 - y3) * (x - x3) + (x3 - x2) * (y - y3)) / det;
        let l2 = ((y3 - y1) * (x - x3) + (x1 - x3) * (y - y3)) / det;
        let l3 = 1.0 - l1 - l2;
        [l1, l2, l3].iter().all(|l| *l >= -1e-9).then_some([l1, l2, l3])
    }
}

impl TinModel {
    pub fn triangle_count(&self) -> usize {
        self.tri.len() / 3
    }
    pub fn corners(&self, k: usize) -> [usize; 3] {
        [0, 1, 2].map(|j| self.tri[3 * k + j] as usize)
    }
    /// Köşenin dünya koordinatı.
    pub fn world(&self, v: usize) -> [f64; 3] {
        [self.x[v] + self.origin[0], self.y[v] + self.origin[1], self.z[v]]
    }
    /// Plan (izdüşüm) alanı, m².
    pub fn plan_area_of(&self, k: usize) -> f64 {
        let ([a, b, c], x, y) = (self.corners(k), &self.x, &self.y);
        ((x[b] - x[a]) * (y[c] - y[a]) - (x[c] - x[a]) * (y[b] - y[a])).abs() / 2.0
    }
    pub fn plan_area(&self) -> f64 {
        (0..self.triangle_count()).fold(0.0, |s, k| s + self.plan_area_of(k))
    }
    fn normal(&self, k: usize) -> [f64; 3] {
        let ([a, b, c], x, y, z) = (self.corners(k), &self.x, &self.y, &self.z);
        let (ux, uy, uz) = (x[b] - x[a], y[b] - y[a], z[b] - z[a]);
        let (wx, wy, wz) = (x[c] - x[a], y[c] - y[a], z[c] - z[a]);
        [uy * wz - uz * wy, uz * wx - ux * wz, ux * wy - uy * wx]
    }
    /// Üçgen düzleminin eğimi (dz/dx, dz/dy); dikey üçgende `None`.
    pub fn gradient(&self, k: usize) -> Option<[f64; 2]> {
        let [nx, ny, nz] = self.normal(k);
        (nz.abs() >= 1e-12).then_some([-nx / nz, -ny / nz])
    }
    /// Eğim (%) ve bakı (yüzeyin aşağı baktığı yön; grad, kuzeyden saat yönünde). Dikey üçgende NaN.
    pub fn slope_at(&self, k: usize) -> [f64; 2] {
        let Some([gx, gy]) = self.gradient(k) else { return [f64::NAN; 2] };
        [(gx * gx + gy * gy).sqrt() * 100.0, azimuth_grad(-gx, -gy)]
    }
    /// Benzersiz kenarlar (tel kafes): köşe çiftleri.
    pub fn edges(&self) -> Vec<[u32; 2]> {
        let mut seen = std::collections::HashSet::with_capacity(self.tri.len() / 2);
        let sides = self.tri.chunks_exact(3).flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]]);
        sides.filter(|[a, b]| seen.insert((*a.min(b), *a.max(b)))).collect()
    }
}

/// Eğim yönü gibi açılar: kuzeyden saat yönünde, grad.
pub fn azimuth_grad(ux: f64, uy: f64) -> f64 {
    let a = to_degrees(atan2(ux, uy)) * 400.0 / 360.0;
    if a < 0.0 {
        a + 400.0
    } else {
        a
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
