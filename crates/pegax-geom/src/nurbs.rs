//! Düğüm vektörlü eğri (SPLINE): değer ve türev, bölme, noktalardan geçirme, kırıklara çevirme.

use crate::math::{atan2, hypot};

pub type P3 = [f64; 3];

/// Kontrol noktası: x, y, kot, ağırlık (koordinat ağırlıkla çarpılmamış).
#[derive(Clone, Debug, PartialEq)]
pub struct Nurbs {
    pub degree: usize,
    pub knots: Vec<f64>,
    pub ctrl: Vec<[f64; 4]>,
}

/// Bir eğrinin kırık sayısı sınırı.
const MOST: usize = 20_000;

impl Nurbs {
    /// Tutarsız tanımda (düğüm sayısı, azalan düğüm, sıfır ağırlık) yok.
    pub fn new(degree: usize, knots: Vec<f64>, ctrl: Vec<[f64; 4]>) -> Option<Nurbs> {
        let n = ctrl.len();
        let sound = (1..=25).contains(&degree)
            && n > degree
            && knots.len() == n + degree + 1
            && knots.iter().all(|k| k.is_finite())
            && knots.windows(2).all(|w| w[0] <= w[1])
            && ctrl.iter().flatten().all(|v| v.is_finite())
            && ctrl.iter().all(|c| c[3] > 0.0);
        let c = Nurbs { degree, knots, ctrl };
        (sound && c.domain()[0] < c.domain()[1]).then_some(c)
    }
    pub fn domain(&self) -> [f64; 2] {
        [self.knots[self.degree], self.knots[self.ctrl.len()]]
    }
    fn span(&self, u: f64) -> usize {
        let n = self.ctrl.len();
        let k = self.knots.partition_point(|k| *k <= u);
        // son düğümde son dolu aralık
        let mut k = k.clamp(self.degree + 1, n) - 1;
        while k > self.degree && self.knots[k] == self.knots[k + 1] {
            k -= 1;
        }
        k
    }
    fn weighted(&self, i: usize) -> [f64; 4] {
        let c = self.ctrl[i];
        [c[0] * c[3], c[1] * c[3], c[2] * c[3], c[3]]
    }
    /// Eş koordinatta değer ve birinci, ikinci türev.
    fn homogeneous(&self, u: f64) -> [[f64; 4]; 3] {
        let (p, k) = (self.degree, self.span(u));
        let mut d: Vec<[f64; 4]> = (k - p..=k).map(|i| self.weighted(i)).collect();
        let mut out = [[0.0; 4]; 3];
        // de Boor: son adımdaki iki nokta birinci, ondan önceki üç nokta ikinci türevi verir
        for r in 1..=p {
            if r == p {
                let w = self.knots[k + 1] - self.knots[k];
                (0..4).for_each(|c| out[1][c] = p as f64 * (d[p][c] - d[p - 1][c]) / w);
            }
            if r + 1 == p {
                let t = |i: usize| self.knots[i];
                let first = |j: usize, c: usize| (d[j][c] - d[j - 1][c]) / (t(j + 1 + k - r) - t(j + k - p));
                let w = t(k + 1) - t(k);
                (0..4).for_each(|c| out[2][c] = (p * (p - 1)) as f64 * (first(p, c) - first(p - 1, c)) / w);
            }
            for j in (r..=p).rev() {
                let (a, b) = (self.knots[j + k - p], self.knots[j + 1 + k - r]);
                let s = (u - a) / (b - a);
                (0..4).for_each(|c| d[j][c] = (1.0 - s) * d[j - 1][c] + s * d[j][c]);
            }
        }
        out[0] = d[p];
        out
    }
    pub fn at(&self, u: f64) -> P3 {
        let h = self.homogeneous(u)[0];
        [h[0] / h[3], h[1] / h[3], h[2] / h[3]]
    }
    /// Yer, planda birinci ve ikinci türev.
    pub fn derivatives(&self, u: f64) -> (P3, [f64; 2], [f64; 2]) {
        let [h, d, e] = self.homogeneous(u);
        let p = [h[0] / h[3], h[1] / h[3], h[2] / h[3]];
        let first = [0, 1].map(|c| (d[c] - d[3] * p[c]) / h[3]);
        let second = [0, 1].map(|c| (e[c] - 2.0 * d[3] * first[c] - e[3] * p[c]) / h[3]);
        (p, first, second)
    }
    /// Tanım aralığındaki ayrı düğümler.
    pub fn breaks(&self) -> Vec<f64> {
        let [a, b] = self.domain();
        let mut out = vec![a];
        for k in self.knots.iter().copied().filter(|k| *k > a && *k <= b) {
            if k > out[out.len() - 1] {
                out.push(k);
            }
        }
        out
    }
    /// Kırıklar: art arda iki parçanın dönüşü `turn` radyanı aşmaz. Parametreleriyle.
    pub fn flatten(&self, turn: f64) -> Vec<(f64, P3)> {
        let b = self.breaks();
        let mut out = vec![(b[0], self.at(b[0]))];
        for w in b.windows(2) {
            self.divide((w[0], out[out.len() - 1].1), (w[1], self.at(w[1])), turn, 0, &mut out);
        }
        out
    }
    fn divide(&self, a: (f64, P3), b: (f64, P3), turn: f64, depth: u32, out: &mut Vec<(f64, P3)>) {
        let u = (a.0 + b.0) / 2.0;
        let m = self.at(u);
        let (v, w) = ([m[0] - a.1[0], m[1] - a.1[1]], [b.1[0] - m[0], b.1[1] - m[1]]);
        let bend = atan2(v[0] * w[1] - v[1] * w[0], v[0] * w[0] + v[1] * w[1]).abs();
        // ortası düz görünen S eğrisi de bölünsün diye en az iki kat
        if depth < 2 || bend > turn && depth < 12 && out.len() < MOST {
            self.divide(a, (u, m), turn, depth + 1, out);
            self.divide((u, m), b, turn, depth + 1, out);
        } else {
            out.push((u, m));
            out.push(b);
        }
    }
    /// `u`'ya bir düğüm ekler; eğri değişmez.
    fn insert(&mut self, u: f64) {
        let (p, k) = (self.degree, self.span(u));
        let old: Vec<[f64; 4]> = (0..self.ctrl.len()).map(|i| self.weighted(i)).collect();
        let mut new = Vec::with_capacity(old.len() + 1);
        for i in 0..=old.len() {
            new.push(if i + p <= k {
                old[i]
            } else if i > k {
                old[i - 1]
            } else {
                let s = (u - self.knots[i]) / (self.knots[i + p] - self.knots[i]);
                [0, 1, 2, 3].map(|c| (1.0 - s) * old[i - 1][c] + s * old[i][c])
            });
        }
        self.ctrl = new.into_iter().map(|h| [h[0] / h[3], h[1] / h[3], h[2] / h[3], h[3]]).collect();
        self.knots.insert(self.knots.partition_point(|k| *k <= u), u);
    }
    /// `u0`–`u1` arası; geometri aynıdır.
    pub fn part(&self, u0: f64, u1: f64) -> Option<Nurbs> {
        let [a, b] = self.domain();
        let (u0, u1) = (u0.max(a), u1.min(b));
        if u1 - u0 <= 1e-12 * (b - a) {
            return None;
        }
        let (mut c, p) = (self.clone(), self.degree);
        for u in [u0, u1] {
            while c.knots.iter().filter(|k| **k == u).count() < p {
                c.insert(u);
            }
        }
        let first = c.knots.partition_point(|k| *k < u0);
        let last = c.knots.partition_point(|k| *k <= u1);
        // uçta `p` düğüm: aradaki kontrol noktaları; yazarken uca bir düğüm daha
        let inner = &c.knots[first..last];
        let lead = inner.iter().filter(|k| **k == u0).count() - p;
        let trail = inner.iter().filter(|k| **k == u1).count() - p;
        let inner = &inner[lead..inner.len() - trail];
        let from = first + lead - 1;
        let n = inner.len() + 1 - p;
        let mut knots = vec![u0];
        knots.extend(inner);
        knots.push(u1);
        Nurbs::new(p, knots, c.ctrl.get(from..from + n)?.to_vec())
    }
    pub fn reversed(&self) -> Nurbs {
        let s = self.knots[0] + self.knots[self.knots.len() - 1];
        Nurbs {
            degree: self.degree,
            knots: self.knots.iter().rev().map(|k| s - k).collect(),
            ctrl: self.ctrl.iter().rev().copied().collect(),
        }
    }

    /// Kontrol noktalarından; kapalıda dönemlidir. İkiden az noktada yok.
    pub fn from_control(p: &[P3], closed: bool) -> Option<Nurbs> {
        let point = |q: &P3| [q[0], q[1], q[2], 1.0];
        let mut ctrl: Vec<[f64; 4]> = p.iter().map(point).collect();
        if closed && p.len() >= 3 {
            ctrl.extend(p[..3].iter().map(point));
            let knots = (0..ctrl.len() + 4).map(|k| k as f64 - 3.0).collect();
            return Nurbs::new(3, knots, ctrl);
        }
        let d = 3.min(p.len().saturating_sub(1));
        let inner = p.len().checked_sub(d)?;
        let knots = (0..p.len() + d + 1).map(|k| (k as f64 - d as f64).clamp(0.0, inner as f64)).collect();
        Nurbs::new(d, knots, ctrl)
    }
    /// Verilen noktalardan geçen, eğriliği sürekli üçüncü derece eğri. Parametre kiriş boyudur; açık eğrinin uçlarında
    /// eğrilik sıfırdır.
    pub fn through(p: &[P3], closed: bool) -> Option<Nurbs> {
        let mut q: Vec<P3> = vec![];
        for v in p {
            if q.last().is_none_or(|l| l[..2] != v[..2]) {
                q.push(*v);
            }
        }
        if closed && q.len() > 2 && q[0][..2] == q[q.len() - 1][..2] {
            q.pop();
        }
        let closed = closed && q.len() > 2;
        if closed {
            q.push(q[0]);
        }
        let n = q.len();
        if n < 2 {
            return None;
        }
        let mut t = vec![0.0];
        q.windows(2).for_each(|w| t.push(t[t.len() - 1] + hypot(w[1][0] - w[0][0], w[1][1] - w[0][1])));
        let h: Vec<f64> = t.windows(2).map(|w| w[1] - w[0]).collect();
        let slope = |i: usize| [0, 1, 2].map(|c| (q[i + 1][c] - q[i][c]) / h[i]);
        let m = if closed { cyclic(&h, &slope) } else { open(&h, &slope) };
        // her aralığın Bezier noktaları, sonra kontrol noktaları kutupsal biçimden
        let bezier = |i: usize| {
            let (a, b, w) = (q[i], q[i + 1], h[i] / 3.0);
            [a, [0, 1, 2].map(|c| a[c] + m[i][c] * w), [0, 1, 2].map(|c| b[c] - m[i + 1][c] * w), b]
        };
        let mut knots = vec![0.0; 3];
        knots.extend(&t);
        knots.extend([t[n - 1]; 3]);
        let ctrl = (0..n + 2).map(|i| {
            let i0 = i.saturating_sub(1).min(n - 2);
            let mut b = bezier(i0);
            for (r, u) in knots[i + 1..i + 4].iter().enumerate() {
                let s = (u - t[i0]) / h[i0];
                for j in 0..3 - r {
                    b[j] = [0, 1, 2].map(|c| (1.0 - s) * b[j][c] + s * b[j + 1][c]);
                }
            }
            [b[0][0], b[0][1], b[0][2], 1.0]
        });
        let ctrl = ctrl.collect();
        Nurbs::new(3, knots, ctrl)
    }
    /// Uçları ve uçlardaki türevleri verilen üçüncü derece parçalardan; `t` parametreleri artar.
    pub fn hermite(t: &[f64], p: &[P3], m: &[[f64; 2]]) -> Option<Nurbs> {
        let n = p.len();
        if n < 2 || t.len() != n || m.len() != n {
            return None;
        }
        let mut knots = vec![t[0]; 4];
        let mut ctrl = vec![[p[0][0], p[0][1], p[0][2], 1.0]];
        for i in 0..n - 1 {
            let w = (t[i + 1] - t[i]) / 3.0;
            let dz = (p[i + 1][2] - p[i][2]) / 3.0;
            ctrl.push([p[i][0] + m[i][0] * w, p[i][1] + m[i][1] * w, p[i][2] + dz, 1.0]);
            ctrl.push([p[i + 1][0] - m[i + 1][0] * w, p[i + 1][1] - m[i + 1][1] * w, p[i + 1][2] - dz, 1.0]);
            if i + 2 < n {
                // türev de sürekli olsa teğetler ayrı büyüklükte olabilir: üç katlı düğüm
                ctrl.push([p[i + 1][0], p[i + 1][1], p[i + 1][2], 1.0]);
                knots.extend([t[i + 1]; 3]);
            }
        }
        ctrl.push([p[n - 1][0], p[n - 1][1], p[n - 1][2], 1.0]);
        knots.extend([t[n - 1]; 4]);
        Nurbs::new(3, knots, ctrl)
    }
}

/// Doğal uçlu üçlü köşegen: noktalardaki türevler.
fn open(h: &[f64], slope: &dyn Fn(usize) -> P3) -> Vec<P3> {
    let n = h.len() + 1;
    if n == 2 {
        return vec![slope(0); 2];
    }
    let mut a = vec![0.0; n];
    let mut b = vec![2.0; n];
    let mut c = vec![0.0; n];
    let mut d = vec![[0.0; 3]; n];
    (c[0], d[0]) = (1.0, slope(0).map(|s| 3.0 * s));
    (a[n - 1], d[n - 1]) = (1.0, slope(n - 2).map(|s| 3.0 * s));
    for i in 1..n - 1 {
        row(h[i - 1], h[i], slope(i - 1), slope(i), i, &mut a, &mut b, &mut c, &mut d);
    }
    solve(&a, &b, &c, d)
}
#[allow(clippy::too_many_arguments)]
fn row(p: f64, q: f64, s: P3, t: P3, i: usize, a: &mut [f64], b: &mut [f64], c: &mut [f64], d: &mut [P3]) {
    (a[i], b[i], c[i]) = (q, 2.0 * (p + q), p);
    d[i] = [0, 1, 2].map(|k| 3.0 * (q * s[k] + p * t[k]));
}
fn solve(a: &[f64], b: &[f64], c: &[f64], mut d: Vec<P3>) -> Vec<P3> {
    let n = b.len();
    let mut e = vec![0.0; n];
    let mut w = b[0];
    d[0] = d[0].map(|v| v / w);
    for i in 1..n {
        e[i - 1] = c[i - 1] / w;
        w = b[i] - a[i] * e[i - 1];
        d[i] = [0, 1, 2].map(|k| (d[i][k] - a[i] * d[i - 1][k]) / w);
    }
    for i in (0..n - 1).rev() {
        d[i] = [0, 1, 2].map(|k| d[i][k] - e[i] * d[i + 1][k]);
    }
    d
}
/// Dönemli eğri: köşedeki denklem de dönemlidir (Sherman–Morrison).
fn cyclic(h: &[f64], slope: &dyn Fn(usize) -> P3) -> Vec<P3> {
    let n = h.len();
    let (mut a, mut b, mut c) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    let mut d = vec![[0.0; 3]; n];
    for i in 0..n {
        let j = (i + n - 1) % n;
        row(h[j], h[i], slope(j), slope(i), i, &mut a, &mut b, &mut c, &mut d);
    }
    let (corner, last) = (a[0], c[n - 1]);
    let g = -b[0];
    b[0] -= g;
    b[n - 1] -= corner * last / g;
    let mut u = vec![[0.0; 3]; n];
    (u[0], u[n - 1]) = ([g; 3], [last; 3]);
    let (x, z) = (solve(&a, &b, &c, d), solve(&a, &b, &c, u));
    let k = [0, 1, 2].map(|k| (x[0][k] + corner * x[n - 1][k] / g) / (1.0 + z[0][k] + corner * z[n - 1][k] / g));
    let mut m: Vec<P3> = x.iter().zip(&z).map(|(x, z)| [0, 1, 2].map(|c| x[c] - k[c] * z[c])).collect();
    m.push(m[0]);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: P3, b: P3, tol: f64) {
        assert!((0..3).all(|k| (a[k] - b[k]).abs() < tol), "{a:?} {b:?}");
    }

    const P: [P3; 5] = [[0.0, 0.0, 1.0], [10.0, 5.0, 2.0], [20.0, -3.0, 3.0], [35.0, 4.0, 4.0], [40.0, 20.0, 5.0]];

    /// Çeyrek çember: ağırlıklı ikinci derece eğri her yerde yarıçap uzaklığındadır; türev merkeze diktir.
    #[test]
    fn circle() {
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let c = Nurbs::new(2, vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0], vec![[5.0, 0.0, 0.0, 1.0], [5.0, 5.0, 0.0, w], [0.0, 5.0, 0.0, 1.0]])
            .unwrap();
        for k in 0..=20 {
            let (p, d, e) = c.derivatives(k as f64 / 20.0);
            assert!((p[0].hypot(p[1]) - 5.0).abs() < 1e-14);
            assert!((p[0] * d[0] + p[1] * d[1]).abs() < 1e-13);
            // eğrilik 1/5
            let k = (d[0] * e[1] - d[1] * e[0]) / d[0].hypot(d[1]).powi(3);
            assert!((k - 0.2).abs() < 1e-13, "{k}");
        }
    }

    /// Eğri verilen noktalardan geçer, birinci ve ikinci türevi düğümlerde süreklidir; açıkta uç eğriliği sıfırdır.
    #[test]
    fn passes_through() {
        for closed in [false, true] {
            let c = Nurbs::through(&P, closed).unwrap();
            let b = c.breaks();
            assert_eq!(b.len(), 5 + closed as usize);
            for (u, p) in b.iter().zip(&P) {
                near(c.at(*u), *p, 1e-12);
            }
            let gap = |u: f64, v: f64| {
                let (x, y) = (c.derivatives(u), c.derivatives(v));
                assert!((0..2).all(|k| (x.1[k] - y.1[k]).abs() < 1e-7 && (x.2[k] - y.2[k]).abs() < 1e-6), "{x:?} {y:?}");
            };
            b[1..b.len() - 1].iter().for_each(|u| gap(u - 1e-9, *u));
            if closed {
                gap(b[0], b[5] - 1e-9);
            } else {
                assert!(c.derivatives(0.0).2.iter().all(|v| v.abs() < 1e-12));
            }
        }
    }

    /// Düğüm eklemek ve bölmek eğriyi değiştirmez; ters çevrilen eğri aynı noktalardan geçer.
    #[test]
    fn cut() {
        for c in [Nurbs::through(&P, false).unwrap(), Nurbs::from_control(&P, true).unwrap(), Nurbs::from_control(&P, false).unwrap()] {
            let [a, b] = c.domain();
            let (u, v) = (a + 0.3 * (b - a), a + 0.8 * (b - a));
            for (u, v) in [(u, v), (a, u), (v, b), (a, b), (c.breaks()[1], b)] {
                let d = c.part(u, v).unwrap();
                assert_eq!(d.domain(), [u, v]);
                for k in 0..=50 {
                    let t = (u + (v - u) * k as f64 / 50.0).min(v);
                    near(c.at(t), d.at(t), 1e-12);
                }
            }
            near(c.reversed().at(c.reversed().domain()[0]), c.at(b), 1e-12);
        }
    }

    /// Kırıklar eğrinin üzerindedir ve dönüş sınırı aşılmaz.
    #[test]
    fn flat() {
        let c = Nurbs::through(&P, false).unwrap();
        let v = c.flatten(0.02);
        assert!(v.len() > 50 && v.windows(2).all(|w| w[0].0 < w[1].0));
        v.iter().for_each(|(u, p)| near(c.at(*u), *p, 1e-12));
    }
}
