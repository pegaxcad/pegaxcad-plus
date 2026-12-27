//! Güzergâh araçları: arazide verilen eğimle sıfır çizgisi, ölçülmüş noktalardan en küçük kareler ekseni, noktadan geçen kurp.

use crate::alignment::{Alignment, Pi};
use pegax_geom::math::{atan2, exp, hypot, ln};
use pegax_tin::Tin;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

type P2 = [f64; 2];

struct Open(f64, usize);
impl PartialEq for Open {
    fn eq(&self, o: &Open) -> bool {
        self.cmp(o) == Ordering::Equal
    }
}
impl Eq for Open {}
impl PartialOrd for Open {
    fn partial_cmp(&self, o: &Open) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Open {
    fn cmp(&self, o: &Open) -> Ordering {
        o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
    }
}

/// Aramanın ızgarası: iki nokta arası bu kadar adımdır.
const CELLS: f64 = 90.0;
/// Dönüşün bedeli (her 45° için adım boyunun katı); yol gereksiz kırılmasın.
const TURN: f64 = 0.6;
/// En uzun adım, göz; aralarında asal bütün yönler açı sırasıyla denenir. Yön azsa dik yamaçta eğimi tutan yön bulunmaz.
const FAR: i32 = 5;
fn ways() -> Vec<([i32; 2], f64)> {
    let gcd = |mut a: i32, mut b: i32| {
        while b != 0 {
            (a, b) = (b, a % b);
        }
        a.abs()
    };
    let all = (-FAR..=FAR).flat_map(|x| (-FAR..=FAR).map(move |y| [x, y])).filter(|d| gcd(d[0], d[1]) == 1);
    all.map(|d| (d, atan2(d[1] as f64, d[0] as f64))).collect()
}

/// Arazi üstünde, hiçbir parçası `grade`'den (ondalık) dik olmayan en kısa yol; kotuyla. Yoksa `None`.
/// Izgara `a`–`b` doğrultusundadır; sonuç taslaktır.
pub fn zero_line(t: &Tin, a: P2, b: P2, grade: f64) -> Option<Vec<[f64; 3]>> {
    let whole = hypot(b[0] - a[0], b[1] - a[1]);
    if !(whole > 1e-6 && grade > 0.0) {
        return None;
    }
    let step = whole / CELLS;
    let u = [(b[0] - a[0]) / whole, (b[1] - a[1]) / whole];
    // a (margin, half) düğümünde, b (margin + CELLS, half) düğümünde
    let (margin, half) = (40i32, 90i32);
    let (nx, ny) = (CELLS as i32 + 2 * margin + 1, 2 * half + 1);
    let place = |i: i32, j: i32| {
        let (x, y) = ((i - margin) as f64 * step, (j - half) as f64 * step);
        [a[0] + u[0] * x - u[1] * y, a[1] + u[1] * x + u[0] * y]
    };
    let z: Vec<f64> = (0..nx * ny).map(|k| place(k % nx, k / nx)).map(|p| t.z_at(p[0], p[1])).collect();
    let id = |i: i32, j: i32| (j * nx + i) as usize;
    let (from, to) = (id(margin, half), id(margin + CELLS as i32, half));
    if z[from].is_nan() || z[to].is_nan() {
        return None;
    }
    let between = |x: f64, y: f64| {
        let (i, j) = (x.floor(), y.floor());
        let (f, g) = (x - i, y - j);
        let at = |a: i32, b: i32, w: f64| if w == 0.0 { 0.0 } else { w * z[id(i as i32 + a, j as i32 + b)] };
        at(0, 0, (1.0 - f) * (1.0 - g)) + at(1, 0, f * (1.0 - g)) + at(0, 1, (1.0 - f) * g) + at(1, 1, f * g)
    };
    // durum: düğüm ve geliş yönü
    let list = ways();
    let ways = list.len();
    let mut cost = vec![f64::INFINITY; z.len() * ways];
    let mut back = vec![usize::MAX; z.len() * ways];
    let mut heap = BinaryHeap::new();
    let left = |n: usize| hypot(((n as i32 % nx) - margin) as f64 - CELLS, ((n as i32 / nx) - half) as f64);
    for w in 0..ways {
        cost[from * ways + w] = 0.0;
        heap.push(Open(left(from), from * ways + w));
    }
    let mut done = vec![false; cost.len()];
    while let Some(Open(_, s)) = heap.pop() {
        if std::mem::replace(&mut done[s], true) {
            continue;
        }
        let (n, w) = (s / ways, s % ways);
        if n == to {
            let mut path = vec![];
            let mut s = s;
            while s != usize::MAX {
                let n = s / ways;
                let p = place(n as i32 % nx, n as i32 / nx);
                path.push([p[0], p[1], z[n]]);
                s = back[s];
            }
            path.reverse();
            return Some(straight(&path));
        }
        let (i, j) = (n as i32 % nx, n as i32 / nx);
        for (v, (d, angle)) in list.iter().enumerate() {
            let (p, q) = (i + d[0], j + d[1]);
            if p < 0 || q < 0 || p >= nx || q >= ny {
                continue;
            }
            let m = id(p, q);
            let l = hypot(d[0] as f64, d[1] as f64);
            // adımın içi de eğimi tutmalıdır
            let parts = d[0].abs().max(d[1].abs());
            let mut last = z[n];
            let steep = (1..=parts).any(|k| {
                let next = if k == parts {
                    z[m]
                } else {
                    between(i as f64 + (d[0] * k) as f64 / parts as f64, j as f64 + (d[1] * k) as f64 / parts as f64)
                };
                let far = (next - std::mem::replace(&mut last, next)).abs();
                far.is_nan() || far > grade * l * step / parts as f64 * (1.0 + 1e-9)
            });
            if steep {
                continue;
            }
            let turn = (angle - list[w].1).abs();
            let turn = turn.min(std::f64::consts::TAU - turn) * 4.0 / std::f64::consts::PI;
            let c = cost[s] + l + if n == from { 0.0 } else { TURN * turn };
            let k = m * ways + v;
            if c < cost[k] {
                (cost[k], back[k]) = (c, s);
                heap.push(Open(c + left(m), k));
            }
        }
    }
    None
}
/// Aynı doğru üstündeki ara noktaları, eğim değişmiyorsa atar.
fn straight(p: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let mut out: Vec<[f64; 3]> = vec![];
    for q in p {
        if let [.., a, b] = out[..] {
            let (d, e) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [q[0] - b[0], q[1] - b[1], q[2] - b[2]]);
            let (l, m) = (hypot(d[0], d[1]), hypot(e[0], e[1]));
            if (d[0] * e[1] - d[1] * e[0]).abs() < 1e-9 * l * m && (d[2] / l - e[2] / m).abs() < 1e-6 {
                out.pop();
            }
        }
        out.push(*q);
    }
    out
}

/// Noktaların eksenden sağa uzaklıkları.
pub fn offsets(a: &Alignment, p: &[P2]) -> Vec<[f64; 2]> {
    let list: Vec<(f64, P2)> = a.stations(0.05).into_iter().map(|s| (s, a.at(s).p)).collect();
    let one = |q: &P2| {
        let mut best = (f64::INFINITY, 0.0);
        for w in list.windows(2) {
            let ((s0, a), (s1, b)) = (w[0], w[1]);
            let d = [b[0] - a[0], b[1] - a[1]];
            let l = d[0] * d[0] + d[1] * d[1];
            let t = if l > 0.0 { (((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0) } else { 0.0 };
            let far = hypot(a[0] + d[0] * t - q[0], a[1] + d[1] * t - q[1]);
            if far < best.0 {
                best = (far, s0 + (s1 - s0) * t);
            }
        }
        let mut s = best.1;
        for _ in 0..4 {
            let c = a.at(s);
            s = (s + (q[0] - c.p[0]) * c.u[0] + (q[1] - c.p[1]) * c.u[1]).clamp(0.0, a.length);
        }
        let c = a.at(s);
        [s, (q[0] - c.p[0]) * c.u[1] - (q[1] - c.p[1]) * c.u[0]]
    };
    p.iter().map(one).collect()
}

/// En uygun eksen ve noktaların (istasyon, sağa uzaklık) artıkları.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub pis: Vec<Pi>,
    pub residuals: Vec<[f64; 2]>,
    pub rms: f64,
}

const LEAST_R: f64 = 5.0;
/// `v`: değiştirgeler; uçlar, ilk ve son noktanın (`p`) uç teğetlerindeki dik ayaklarıdır.
fn axis(v: &[f64], spiral: bool, p: &[P2]) -> Option<(Vec<Pi>, Alignment)> {
    // uç: x y; iç: x y R (ve √Ls)
    let own = if spiral { 4 } else { 3 };
    let inner = (v.len() - 4) / own;
    let mut pis = vec![Pi { x: v[0], y: v[1], ..Default::default() }];
    for k in 0..inner {
        let q = &v[2 + own * k..];
        if !(LEAST_R..1e6).contains(&q[2]) {
            return None;
        }
        let ls = if spiral { q[3] * q[3] } else { 0.0 };
        pis.push(Pi { x: q[0], y: q[1], r: Some(q[2]), ls: Some(ls), ..Default::default() });
    }
    pis.push(Pi { x: v[v.len() - 2], y: v[v.len() - 1], ..Default::default() });
    let n = pis.len();
    for (end, next, q) in [(0, 1, p[0]), (n - 1, n - 2, p[p.len() - 1])] {
        let (a, b) = ([pis[next].x, pis[next].y], [pis[end].x, pis[end].y]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let t = ((q[0] - a[0]) * d[0] + (q[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]);
        if t.is_nan() || t <= 0.0 {
            return None;
        }
        (pis[end].x, pis[end].y) = (a[0] + d[0] * t, a[1] + d[1] * t);
    }
    let a = Alignment::new(&pis, || 100.0, |_| 0.0).ok()?;
    Some((pis, a))
}
fn miss(v: &[f64], spiral: bool, p: &[P2]) -> Option<Vec<f64>> {
    Some(offsets(&axis(v, spiral, p)?.1, p).iter().map(|o| o[1]).collect())
}
fn cost(r: &[f64]) -> f64 {
    r.iter().map(|r| r * r).sum()
}
/// Levenberg–Marquardt, sayısal türevle.
fn refine(v: &mut Vec<f64>, spiral: bool, p: &[P2]) -> Option<f64> {
    let mut r = miss(v, spiral, p)?;
    let mut lambda = 1e-3;
    let n = v.len();
    for _ in 0..40 {
        let now = cost(&r);
        let mut j = vec![vec![0.0; r.len()]; n];
        for k in 0..n {
            let mut w = v.clone();
            w[k] += 1e-4;
            let Some(s) = miss(&w, spiral, p) else { continue };
            j[k] = s.iter().zip(&r).map(|(a, b)| (a - b) / 1e-4).collect();
        }
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        let mut better = false;
        for _ in 0..12 {
            let mut m: Vec<Vec<f64>> = (0..n).map(|a| (0..n).map(|b| dot(&j[a], &j[b])).chain([-dot(&j[a], &r)]).collect()).collect();
            (0..n).for_each(|a| m[a][a] += lambda * (m[a][a] + 1e-6));
            let step = solve(&mut m);
            let w: Vec<f64> = v.iter().zip(&step).map(|(a, b)| a + b).collect();
            match miss(&w, spiral, p).filter(|s| cost(s) < now) {
                Some(s) => {
                    (*v, r, lambda, better) = (w, s, (lambda / 5.0).max(1e-12), true);
                    break;
                }
                None => lambda *= 5.0,
            }
        }
        if !better || now - cost(&r) < 1e-10 * now {
            break;
        }
    }
    Some(cost(&r))
}
fn solve(m: &mut [Vec<f64>]) -> Vec<f64> {
    let n = m.len();
    for c in 0..n {
        let k = (c..n).max_by(|a, b| m[*a][c].abs().total_cmp(&m[*b][c].abs())).unwrap_or(c);
        m.swap(c, k);
        if m[c][c].abs() < 1e-300 {
            continue;
        }
        let row = m[c].clone();
        for (i, r) in m.iter_mut().enumerate().filter(|(i, _)| *i != c) {
            let _ = i;
            let f = r[c] / row[c];
            r.iter_mut().zip(&row).skip(c).for_each(|(a, b)| *a -= f * b);
        }
    }
    (0..n).map(|i| if m[i][i].abs() < 1e-300 { 0.0 } else { m[i][n] / m[i][i] }).collect()
}

/// Başlangıç bölmesinde en çok bu kadar nokta kullanılır; oturtma hepsiyle yapılır.
const MOST: usize = 240;

/// Doğru: ağırlık merkezi ve birim doğrultu; ikincisi kareler toplamı.
fn line_of(p: &[P2]) -> ([P2; 2], f64) {
    let n = p.len() as f64;
    let c = p.iter().fold([0.0; 2], |c, p| [c[0] + p[0] / n, c[1] + p[1] / n]);
    let [mut xx, mut xy, mut yy] = [0.0; 3];
    for p in p {
        let d = [p[0] - c[0], p[1] - c[1]];
        (xx, xy, yy) = (xx + d[0] * d[0], xy + d[0] * d[1], yy + d[1] * d[1]);
    }
    let t = atan2(2.0 * xy, xx - yy) / 2.0;
    let mut u = [pegax_geom::math::cos(t), pegax_geom::math::sin(t)];
    let (a, b) = (p[0], p[p.len() - 1]);
    if (b[0] - a[0]) * u[0] + (b[1] - a[1]) * u[1] < 0.0 {
        u = [-u[0], -u[1]];
    }
    (([c, u]), p.iter().map(|p| (p[0] - c[0]) * u[1] - (p[1] - c[1]) * u[0]).map(|d| d * d).sum())
}
/// Daire (Kåsa): yarıçap ve kareler toplamı.
fn circle_of(p: &[P2]) -> Option<(f64, f64)> {
    let c = p[p.len() / 2];
    let mut m = vec![vec![0.0; 4]; 3];
    for p in p {
        let d = [p[0] - c[0], p[1] - c[1]];
        let row = [d[0], d[1], 1.0, d[0] * d[0] + d[1] * d[1]];
        (0..3).for_each(|i| (0..4).for_each(|j| m[i][j] += row[i] * row[j]));
    }
    let v = solve(&mut m);
    let o = [v[0] / 2.0, v[1] / 2.0];
    let r = (v[2] + o[0] * o[0] + o[1] * o[1]).sqrt();
    let far = |p: &P2| hypot(p[0] - c[0] - o[0], p[1] - c[1] - o[1]) - r;
    r.is_finite().then(|| (r, p.iter().map(far).map(|d| d * d).sum()))
}
/// Noktaları sırayla doğru ve yaylara böler (dinamik programlama: kareler toplamı + parça başına bedel), değiştirgeleri verir.
fn split(p: &[P2], tolerance: f64) -> Option<Vec<f64>> {
    let n = p.len();
    let (var, price) = ((tolerance / 2.0).powi(2), 12.0);
    // [son nokta][0 doğru, 1 yay]: bedel, önceki son nokta
    let mut best = vec![[(f64::INFINITY, 0usize); 2]; n + 1];
    best[0][1].0 = 0.0;
    for end in 2..=n {
        for from in 0..=end - 2 {
            let part = &p[from..end];
            let before = best[from][0].0.min(best[from][1].0);
            if before.is_finite() {
                let c = before + price + line_of(part).1 / var;
                if c < best[end][0].0 {
                    best[end][0] = (c, from);
                }
            }
            if end - from > 2 && end < n && best[from][0].0.is_finite() {
                let c = best[from][0].0 + price + circle_of(part).map_or(f64::INFINITY, |c| c.1) / var;
                if c < best[end][1].0 {
                    best[end][1] = (c, from);
                }
            }
        }
    }
    let mut parts = vec![];
    let (mut end, mut kind) = (n, 0);
    while end > 0 {
        let from = best[end][kind].1;
        parts.push((kind, from, end));
        (end, kind) = (from, if kind == 1 || best[from][0].0 <= best[from][1].0 { 0 } else { 1 });
    }
    parts.reverse();
    let mut v = p[0].to_vec();
    let lines: Vec<_> = parts.iter().filter(|q| q.0 == 0).map(|q| line_of(&p[q.1..q.2]).0).collect();
    let arcs: Vec<Option<f64>> = parts
        .windows(2)
        .filter(|w| w[1].0 == 0)
        .map(|w| if w[0].0 == 1 { circle_of(&p[w[0].1..w[0].2]).map(|c| c.0) } else { None })
        .collect();
    for (w, r) in lines.windows(2).zip(arcs) {
        let ([a, u], [b, w]) = (w[0], w[1]);
        let det = u[0] * w[1] - u[1] * w[0];
        if det.abs() < 1e-6 {
            continue;
        }
        let t = ((b[0] - a[0]) * w[1] - (b[1] - a[1]) * w[0]) / det;
        v.extend([a[0] + u[0] * t, a[1] + u[1] * t, r.unwrap_or(4.0 * LEAST_R).clamp(2.0 * LEAST_R, 1e5)]);
    }
    v.extend(p[n - 1]);
    Some(v)
}

/// Yol boyunca sıralı noktalardan eksen: noktalar doğru ve yay parçalarına ayrılır, eksenin bütünü en küçük karelerle oturtulur.
/// `tolerance`: ölçünün beklenen en büyük hatası.
pub fn fit(p: &[P2], tolerance: f64) -> Option<Fitted> {
    let (first, last) = (p.first()?, p.last()?);
    if p.len() < 3 || tolerance.is_nan() || tolerance <= 0.0 || hypot(last[0] - first[0], last[1] - first[1]) < 1e-6 {
        return None;
    }
    // koordinatlar küçük tutulur
    let o = *first;
    let q: Vec<P2> = p.iter().map(|p| [p[0] - o[0], p[1] - o[1]]).collect();
    let few: Vec<P2> = if q.len() <= MOST { q.clone() } else { (0..MOST).map(|i| q[i * (q.len() - 1) / (MOST - 1)]).collect() };
    let mut v = split(&few, tolerance)?;
    let best = loop {
        // yarıçap iki some arasına sığmıyorsa küçültülerek denenir
        if let Some(c) = refine(&mut v, false, &q) {
            break c;
        }
        let n = v.len();
        if n == 4 || v[2..n - 2].chunks(3).all(|c| c[2] <= LEAST_R * 1.01) {
            return None;
        }
        v[2..n - 2].chunks_mut(3).for_each(|c| c[2] = (c[2] * 0.7).max(LEAST_R));
    };
    // klotoid yalnız artığı belirgin küçültüyorsa
    let mut spiral = false;
    if v.len() > 4 && v.len() + (v.len() - 4) / 3 < q.len() {
        let mut w = v[..2].to_vec();
        v[2..v.len() - 2].chunks(3).for_each(|c| w.extend([c[0], c[1], c[2], c[2].sqrt() / 3.0]));
        w.extend(&v[v.len() - 2..]);
        if refine(&mut w, true, &q).is_some_and(|c| c < 0.6 * best && c.is_finite()) {
            (v, spiral) = (w, true);
        }
    }
    let (mut pis, a) = axis(&v, spiral, &q)?;
    let residuals = offsets(&a, &q);
    pis.iter_mut().for_each(|p| (p.x, p.y) = (p.x + o[0], p.y + o[1]));
    let rms = (cost(&residuals.iter().map(|r| r[1]).collect::<Vec<_>>()) / q.len() as f64).sqrt();
    Some(Fitted { pis, residuals, rms })
}

/// `at`. some'nin kurbunu `q`'dan geçiren yarıçap; klotoid boyları korunur. Yoksa `None`.
pub fn radius_through(pis: &[Pi], at: usize, q: P2) -> Option<f64> {
    let off = |lr: f64| {
        let mut p = pis.to_vec();
        p.get_mut(at)?.r = Some(exp(lr));
        p[at].r2 = None;
        let a = Alignment::new(&p, || 100.0, |_| 0.0).ok()?;
        Some(a.project(q).1)
    };
    if at == 0 || at + 1 >= pis.len() {
        return None;
    }
    // 1 m'den 100 km'ye; işaret değişen aralıkta ikiye bölme
    let list: Vec<(f64, f64)> = (0..=400).map(|i| i as f64 / 400.0 * ln(1e5)).filter_map(|x| Some((x, off(x)?))).collect();
    let w = list.windows(2).find(|w| w[0].1 * w[1].1 <= 0.0 && w[1].0 - w[0].0 < 0.05)?;
    let ([mut a, mut b], fa) = ([w[0].0, w[1].0], w[0].1);
    for _ in 0..60 {
        let m = (a + b) / 2.0;
        if off(m)? * fa > 0.0 {
            a = m;
        } else {
            b = m;
        }
    }
    let r = exp((a + b) / 2.0);
    (off((a + b) / 2.0)?.abs() < 1e-3).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pegax_tin::surface;

    fn pi(x: f64, y: f64, r: f64, ls: f64) -> Pi {
        Pi { x, y, r: Some(r), ls: Some(ls), ..Default::default() }
    }

    /// %20 düz yamaç, en çok %8: hiçbir parça %8'i aşmaz, boy en az kot farkı / 0,08.
    #[test]
    fn zero_line_keeps_the_grade() {
        let p: Vec<[f64; 3]> =
            (0..441).map(|k| [(k % 21) as f64 * 50.0, (k / 21) as f64 * 50.0]).map(|p| [p[0], p[1], p[1] * 0.2]).collect();
        let t = Tin::new(surface::build(&p, &[], None, 0.0, "").surface.unwrap().to_tin().unwrap());
        let l = zero_line(&t, [500.0, 300.0], [500.0, 600.0], 0.08).unwrap();
        let length: f64 = l.windows(2).map(|w| hypot(w[1][0] - w[0][0], w[1][1] - w[0][1])).sum();
        assert!(l.windows(2).all(|w| (w[1][2] - w[0][2]).abs() <= 0.08 * hypot(w[1][0] - w[0][0], w[1][1] - w[0][1]) + 1e-6));
        assert!((750.0..900.0).contains(&length), "{length}");
        assert!((l[0][0] - 500.0).abs() < 1e-6 && (l[l.len() - 1][1] - 600.0).abs() < 1e-6);
        // düz gidilebiliyorsa düz gider
        assert_eq!(zero_line(&t, [500.0, 300.0], [500.0, 600.0], 0.25).unwrap().len(), 2);
        assert!(zero_line(&t, [500.0, 300.0], [500.0, 6000.0], 0.25).is_none());
    }

    /// Bilinen eksenden üretilen noktalar: kesin noktalarda eksen geri bulunur, gürültülüde artık gürültü kadardır.
    #[test]
    fn axis_from_points() {
        let want = [pi(0.0, 0.0, 0.0, 0.0), pi(300.0, 0.0, 180.0, 0.0), pi(480.0, 260.0, 220.0, 0.0), pi(800.0, 300.0, 0.0, 0.0)];
        let a = Alignment::new(&want, || 1.0, |_| 0.0).unwrap();
        let n = 60;
        let noise = |i: usize| ((i * 7919 % 101) as f64 / 100.0 - 0.5) * 0.06;
        let at = |k: f64| (0..=n).map(|i| a.at(a.length * i as f64 / n as f64).aside(noise(i) * k)).collect::<Vec<_>>();
        let f = fit(&at(0.0), 0.02).unwrap();
        assert_eq!(f.pis.len(), 4, "{:?}", f.pis);
        assert!(f.rms < 1e-4, "{} {:?}", f.rms, f.pis.iter().map(|p| (p.x, p.y, p.r)).collect::<Vec<_>>());
        for (g, w) in f.pis[1..3].iter().zip(&want[1..3]) {
            assert!(hypot(g.x - w.x, g.y - w.y) < 0.01 && (g.r.unwrap() - w.r.unwrap()).abs() < 0.05, "{g:?}");
        }
        let f = fit(&at(1.0), 0.05).unwrap();
        assert!(f.pis.len() == 4 && f.rms < 0.02, "{} {}", f.pis.len(), f.rms);
        assert!((f.pis[1].r.unwrap() - 180.0).abs() < 1.0);
    }

    #[test]
    fn curve_through_a_point() {
        let mut p = [pi(0.0, 0.0, 0.0, 0.0), pi(300.0, 0.0, 150.0, 30.0), pi(450.0, 300.0, 0.0, 0.0)];
        let a = Alignment::new(&p, || 1.0, |_| 0.0).unwrap();
        let q = a.at((a.curves[0].ts + a.curves[0].st) / 2.0).p;
        p[1].r = Some(90.0);
        assert!((radius_through(&p, 1, q).unwrap() - 150.0).abs() < 1e-3);
        assert_eq!(radius_through(&p, 1, [900.0, 900.0]), None);
    }
}
