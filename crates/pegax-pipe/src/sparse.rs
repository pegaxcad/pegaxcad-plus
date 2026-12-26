//! Seyrek, bakışımlı ve artı tanımlı denklem takımı (LDLᵀ, en az dereceli sıralama). Yapı bir kez çözümlenir, sayılar her yinelemede.

use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

pub struct Solver {
    /// yeni sıra → bilinmeyen, bilinmeyen → yeni sıra
    order: Vec<usize>,
    place: Vec<usize>,
    /// sütunun köşegen altındaki satırları (yeni sıra), artan
    rows: Vec<Vec<usize>>,
}
impl Solver {
    pub fn new(n: usize, pairs: impl Iterator<Item = [usize; 2]>) -> Solver {
        let mut near: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
        for [a, b] in pairs.filter(|p| p[0] != p[1]) {
            near[a].insert(b);
            near[b].insert(a);
        }
        let mut heap: BinaryHeap<Reverse<(usize, usize)>> = (0..n).map(|i| Reverse((near[i].len(), i))).collect();
        let (mut order, mut place, mut cols) = (vec![], vec![usize::MAX; n], vec![]);
        while let Some(Reverse((degree, i))) = heap.pop() {
            if place[i] != usize::MAX || degree != near[i].len() {
                continue;
            }
            place[i] = order.len();
            order.push(i);
            let ring: Vec<usize> = std::mem::take(&mut near[i]).into_iter().collect();
            for &a in &ring {
                near[a].remove(&i);
                near[a].extend(ring.iter().filter(|b| **b != a));
            }
            heap.extend(ring.iter().map(|a| Reverse((near[*a].len(), *a))));
            cols.push(ring);
        }
        let rows = cols.into_iter().map(|c| {
            let mut c: Vec<usize> = c.into_iter().map(|i| place[i]).collect();
            c.sort_unstable();
            c
        });
        Solver { rows: rows.collect(), order, place }
    }
    /// `off`: köşegen dışı (i, j, değer), aynı yere düşenler toplanır. Tekilse yok.
    pub fn solve(&self, diagonal: &[f64], off: impl Iterator<Item = (usize, usize, f64)>, b: &[f64]) -> Option<Vec<f64>> {
        let n = self.order.len();
        let mut d: Vec<f64> = self.order.iter().map(|i| diagonal[*i]).collect();
        let mut l: Vec<Vec<f64>> = self.rows.iter().map(|r| vec![0.0; r.len()]).collect();
        for (i, j, v) in off.filter(|o| o.0 != o.1) {
            let (p, q) = (self.place[i].min(self.place[j]), self.place[i].max(self.place[j]));
            l[p][self.rows[p].binary_search(&q).ok()?] += v;
        }
        let mut x: Vec<f64> = self.order.iter().map(|i| b[*i]).collect();
        for k in 0..n {
            if !(d[k] > 0.0 && d[k].is_finite()) {
                return None;
            }
            let (head, tail) = l.split_at_mut(k + 1);
            let (col, rows) = (&mut head[k], &self.rows[k]);
            for (a, &i) in rows.iter().enumerate() {
                let f = col[a] / d[k];
                d[i] -= f * col[a];
                x[i] -= f * x[k];
                // kalan satırlar i sütununda vardır (dolgu)
                let mut at = 0;
                for (c, &j) in rows.iter().enumerate().skip(a + 1) {
                    at += self.rows[i][at..].binary_search(&j).ok()?;
                    tail[i - k - 1][at] -= f * col[c];
                }
            }
        }
        for k in (0..n).rev() {
            let s: f64 = self.rows[k].iter().zip(&l[k]).map(|(i, v)| v * x[*i]).sum();
            x[k] = (x[k] - s) / d[k];
        }
        let mut out = vec![0.0; n];
        for (k, i) in self.order.iter().enumerate() {
            out[*i] = x[k];
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_laplacian() {
        // 40×40 ızgara: bilinen çözümden sağ taraf kurulur
        let n = 40;
        let mut links = vec![];
        for i in 0..n * n {
            if i % n + 1 < n {
                links.push([i, i + 1]);
            }
            if i + n < n * n {
                links.push([i, i + n]);
            }
        }
        let weight = |l: &[usize; 2]| 1.0 + ((l[0] * 7 + l[1] * 13) % 10) as f64;
        let want: Vec<f64> = (0..n * n).map(|i| ((i * 37) % 101) as f64 - 50.0).collect();
        let (mut d, mut b) = (vec![0.0; n * n], vec![0.0; n * n]);
        d[0] = 1.0;
        b[0] = want[0];
        for l in &links {
            let (w, [i, j]) = (weight(l), *l);
            d[i] += w;
            d[j] += w;
            b[i] += w * (want[i] - want[j]);
            b[j] += w * (want[j] - want[i]);
        }
        let s = Solver::new(n * n, links.iter().copied());
        let x = s.solve(&d, links.iter().map(|l| (l[0], l[1], -weight(l))), &b).unwrap();
        assert!(x.iter().zip(&want).all(|(a, b)| (a - b).abs() < 1e-9));
        d[0] -= 2.0;
        assert!(s.solve(&d, links.iter().map(|l| (l[0], l[1], -weight(l))), &b).is_none());
    }
}
