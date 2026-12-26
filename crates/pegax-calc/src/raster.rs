//! Kazı ve arazi düzenleme hesaplarının ızgarası, sıfır ve eşyükselti çizgileri, çokgene uzaklık.

use pegax_geom::math::hypot;
use pegax_tin::analysis::{chain, is_speck};

/// Şevlerin uzanabileceği en büyük yatay uzaklık, m.
const FAR: f64 = 2000.0;

pub type P2 = [f64; 2];
/// `[x0, y0, x1, y1]`
pub type Box4 = [f64; 4];

pub fn dist(a: P2, b: P2) -> f64 {
    hypot(b[0] - a[0], b[1] - a[1])
}
pub fn inside(ring: &[P2], p: P2) -> bool {
    let mut on = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            on = !on;
        }
    }
    on
}
/// Çokgenin kenarındaki en yakın nokta ve kenarın sırası.
pub fn nearest(ring: &[P2], p: P2) -> (P2, usize) {
    let mut best = (f64::INFINITY, ring[0], 0);
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l = dx * dx + dy * dy;
        let t = if l > 0.0 { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l).clamp(0.0, 1.0) } else { 0.0 };
        let q = [a[0] + dx * t, a[1] + dy * t];
        let d = (q[0] - p[0]) * (q[0] - p[0]) + (q[1] - p[1]) * (q[1] - p[1]);
        if d < best.0 {
            best = (d, q, i);
        }
    }
    (best.1, best.2)
}
/// Çokgene uzaklık; içinde 0.
pub fn away(ring: &[P2], p: P2) -> f64 {
    if inside(ring, p) {
        0.0
    } else {
        dist(nearest(ring, p).0, p)
    }
}
pub fn box_of<'a>(p: impl IntoIterator<Item = &'a P2>) -> Box4 {
    p.into_iter().fold([f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY], |b, q| {
        [b[0].min(q[0]), b[1].min(q[1]), b[2].max(q[0]), b[3].max(q[1])]
    })
}
/// İşaretli alan; saat yönünün tersi artı.
pub fn signed_area(r: &[P2]) -> f64 {
    let o = r.first().copied().unwrap_or_default();
    let c = |a: P2, b: P2| (a[0] - o[0]) * (b[1] - o[1]) - (b[0] - o[0]) * (a[1] - o[1]);
    (0..r.len()).map(|i| c(r[i], r[(i + 1) % r.len()])).sum::<f64>() / 2.0
}
/// Alanı olan, sonlu, kendini kesmeyen çokgen; saat yönünün tersine çevrilmiş.
pub fn ring(points: &[P2]) -> Option<Vec<P2>> {
    let mut r = points.to_vec();
    r.dedup_by(|a, b| dist(*a, *b) < 1e-6);
    while r.len() > 1 && dist(r[0], r[r.len() - 1]) < 1e-6 {
        r.pop();
    }
    let n = r.len();
    if n < 3 || !r.iter().flatten().all(|v| v.is_finite()) || signed_area(&r).abs() < 1e-6 {
        return None;
    }
    let turn = |a: P2, b: P2, c: P2| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    for i in 0..n {
        for j in i + 2..n {
            let (a, b, c, d) = (r[i], r[(i + 1) % n], r[j], r[(j + 1) % n]);
            if (i, j) != (0, n - 1) && turn(a, b, c) * turn(a, b, d) < 0.0 && turn(c, d, a) * turn(c, d, b) < 0.0 {
                return None;
            }
        }
    }
    if signed_area(&r) < 0.0 {
        r.reverse();
    }
    Some(r)
}

/// Kare hücrelerin ortasındaki değerler, güneybatıdan; NaN: değer yok.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Raster {
    pub origin: P2,
    pub cell: f64,
    pub nx: usize,
    pub ny: usize,
    pub v: Vec<f64>,
}
impl Raster {
    pub fn new(b: Box4, cell: f64) -> Raster {
        let n = |k: usize| (((b[k + 2] - b[k]) / cell).ceil() as usize).max(1);
        let (nx, ny) = (n(0), n(1));
        Raster { origin: [b[0], b[1]], cell, nx, ny, v: vec![f64::NAN; nx * ny] }
    }
    pub fn center(&self, k: usize) -> P2 {
        [0, 1].map(|i| self.origin[i] + (([k % self.nx, k / self.nx][i]) as f64 + 0.5) * self.cell)
    }
    pub fn fill(mut self, f: impl Fn(P2) -> f64) -> Raster {
        (0..self.v.len()).for_each(|k| self.v[k] = f(self.center(k)));
        self
    }
    pub fn map(&self, f: impl Fn(usize) -> f64) -> Raster {
        Raster { v: (0..self.v.len()).map(f).collect(), ..*self }
    }
    /// `core` çevresinde, kenarında `active` hücre kalmayana kadar büyüyen ağ. Hücre en az `fine` m, sayı en çok `cells`;
    /// [`FAR`] uzaklığa kadar kapanmazsa `None`.
    pub fn settle(core: Box4, fine: f64, cells: f64, f: impl Fn(P2) -> f64, active: impl Fn(f64) -> bool) -> Option<Raster> {
        let mut by = 2.0;
        while by < FAR {
            let b = [core[0] - by, core[1] - by, core[2] + by, core[3] + by];
            let (w, h) = (b[2] - b[0], b[3] - b[1]);
            let cell = (w * h / cells).sqrt().max(fine);
            // önce kaba ağ: taşma erken görülür
            if Raster::new(b, cell.max((w + h) / 200.0)).fill(&f).on_edge(&active) {
                by *= 1.6;
                continue;
            }
            let r = Raster::new(b, cell).fill(&f);
            if !r.on_edge(&active) {
                return Some(r);
            }
            by *= 1.2;
        }
        None
    }
    /// `f`'yi sağlayan bir hücre, değeri bilinmeyen hücreye komşu mu.
    pub fn clipped(&self, f: impl Fn(f64) -> bool) -> bool {
        let pair = |a: f64, b: f64| (a.is_nan() && f(b)) || (b.is_nan() && f(a));
        (0..self.v.len()).any(|k| {
            (k % self.nx + 1 < self.nx && pair(self.v[k], self.v[k + 1]))
                || (k + self.nx < self.v.len() && pair(self.v[k], self.v[k + self.nx]))
        })
    }
    /// Kenardaki hücrelerde `f`'yi sağlayan var mı.
    pub fn on_edge(&self, f: impl Fn(f64) -> bool) -> bool {
        (0..self.v.len()).any(|k| {
            let (i, j) = (k % self.nx, k / self.nx);
            (i == 0 || j == 0 || i + 1 == self.nx || j + 1 == self.ny) && f(self.v[k])
        })
    }
    /// Değerin `level` olduğu çizgiler; hücre ortaları arasındaki kareler ikişer üçgene bölünür.
    pub fn contour(&self, level: f64) -> Vec<Vec<P2>> {
        let mut segs = vec![];
        for j in 0..self.ny.saturating_sub(1) {
            for i in 0..self.nx.saturating_sub(1) {
                let k = j * self.nx + i;
                let q = [k, k + 1, k + self.nx + 1, k + self.nx];
                // hücre ortasından geçen çizgi yuvarlama hatasıyla parçalanmasın
                let z = q.map(|k| self.v[k] - level).map(|z| if z.abs() < 1e-6 { 0.0 } else { z });
                if !(z.iter().any(|z| *z >= 0.0) && z.iter().any(|z| *z < 0.0)) {
                    continue;
                }
                for t in [[0, 1, 2], [0, 2, 3]] {
                    let mut p = vec![];
                    for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                        // iki kare ortak kenarda aynı noktayı bulsun
                        let (a, b) = if q[a] < q[b] { (a, b) } else { (b, a) };
                        if (z[a] >= 0.0) != (z[b] >= 0.0) && !(z[a] + z[b]).is_nan() {
                            let f = z[a] / (z[a] - z[b]);
                            let (u, v) = (self.center(q[a]), self.center(q[b]));
                            p.extend([0, 1].map(|k| u[k] + (v[k] - u[k]) * f - self.origin[k]));
                        }
                    }
                    if let [a, b, c, d] = p[..] {
                        if !is_speck(&[a, b, c, d]) {
                            segs.push([a, b, c, d]);
                        }
                    }
                }
            }
        }
        chain(level, false, &segs, self.origin).into_iter().map(|c| simplify(&c.points, self.cell / 10.0)).collect()
    }
}

/// Doğrudan `tol`'dan az sapan ara noktaları atar.
pub fn simplify(p: &[P2], tol: f64) -> Vec<P2> {
    let mut keep = vec![false; p.len()];
    let mut stack = vec![];
    if !p.is_empty() {
        (keep[0], keep[p.len() - 1]) = (true, true);
        stack.push((0, p.len() - 1));
    }
    while let Some((a, b)) = stack.pop() {
        let far = (a + 1..b).map(|i| (dist(nearest(&[p[a], p[b]], p[i]).0, p[i]), i)).max_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((_, i)) = far.filter(|f| f.0 > tol) {
            keep[i] = true;
            stack.extend([(a, i), (i, b)]);
        }
    }
    p.iter().zip(keep).filter(|k| k.1).map(|k| *k.0).collect()
}
