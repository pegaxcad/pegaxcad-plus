//! Kapalı çizilmemiş sınırlardan parsel: çizgilerin oluşturduğu ağdaki en küçük kapalı alanlar.

use crate::polygon::{area, inside, Shape};
use crate::P2;
use pegax_geom::math::{atan2, hypot};
use std::collections::{HashMap, HashSet};

/// Uçları `tol` içinde buluşan, birbirini kesen çizgilerin kapattığı alanlar. Boşta kalan uçlar atılır, ada olan alanlar
/// içinde bulundukları alandan düşülür.
pub fn faces(lines: &[[P2; 2]], tol: f64) -> Vec<Shape> {
    let mut nodes = Nodes { at: vec![], grid: HashMap::new(), tol };
    let ends: Vec<[usize; 2]> = lines.iter().map(|l| [nodes.id(l[0]), nodes.id(l[1])]).collect();
    // sola göre sıralı süpürme ile kesişimler
    let mut order: Vec<usize> = (0..lines.len()).filter(|&i| ends[i][0] != ends[i][1]).collect();
    let low = |i: usize| lines[i][0][0].min(lines[i][1][0]) - tol;
    let high = |i: usize| lines[i][0][0].max(lines[i][1][0]) + tol;
    order.sort_by(|a, b| low(*a).total_cmp(&low(*b)));
    let mut cuts: Vec<Vec<usize>> = ends.iter().map(|e| e.to_vec()).collect();
    let mut live: Vec<usize> = vec![];
    for i in order {
        live.retain(|j| high(*j) >= low(i));
        for &j in &live {
            meet(&mut nodes, &ends, &mut cuts, i, j);
        }
        live.push(i);
    }
    let mut next: Vec<Vec<usize>> = vec![vec![]; nodes.at.len()];
    let mut seen = HashSet::new();
    for (i, c) in cuts.iter_mut().enumerate() {
        let o = lines[i][0];
        let d = [lines[i][1][0] - o[0], lines[i][1][1] - o[1]];
        let t = |k: usize| (nodes.at[k][0] - o[0]) * d[0] + (nodes.at[k][1] - o[1]) * d[1];
        c.sort_by(|a, b| t(*a).total_cmp(&t(*b)));
        c.dedup();
        for w in c.windows(2) {
            if w[0] != w[1] && seen.insert((w[0].min(w[1]), w[0].max(w[1]))) {
                next[w[0]].push(w[1]);
                next[w[1]].push(w[0]);
            }
        }
    }
    // çıkmaz uçlar
    let mut loose: Vec<usize> = (0..next.len()).filter(|&i| next[i].len() == 1).collect();
    while let Some(i) = loose.pop() {
        if let Some(j) = next[i].pop() {
            next[j].retain(|k| *k != i);
            if next[j].len() == 1 {
                loose.push(j);
            }
        }
    }
    let at = &nodes.at;
    for (i, n) in next.iter_mut().enumerate() {
        let turn = |k: usize| atan2(at[k][1] - at[i][1], at[k][0] - at[i][0]);
        n.sort_by(|a, b| turn(*a).total_cmp(&turn(*b)));
    }
    // her yönlü kenar bir yüzün sınırıdır: varılan köşede saat yönündeki ilk kenara dönülür
    let mut used: HashSet<(usize, usize)> = HashSet::new();
    let (mut solid, mut holes) = (vec![], vec![]);
    for i in 0..next.len() {
        for &first in &next[i] {
            if used.contains(&(i, first)) {
                continue;
            }
            let (mut a, mut b, mut ring) = (i, first, vec![]);
            while used.insert((a, b)) {
                ring.push(at[a]);
                let n = &next[b];
                let k = n.iter().position(|k| *k == a).unwrap_or(0);
                (a, b) = (b, n[(k + n.len() - 1) % n.len()]);
            }
            if area(&ring) > tol * tol {
                solid.push(ring);
            } else if area(&ring) < -tol * tol {
                holes.push(ring);
            }
        }
    }
    let mut out: Vec<Vec<Vec<P2>>> = solid.into_iter().map(|r| vec![r]).collect();
    for h in holes {
        // bütün köşeleri paylaşmayan en küçük kapsayan yüz
        let p = h[0];
        let around = (0..out.len()).filter(|&k| !out[k][0].contains(&p) && inside(&out[k][0], p));
        if let Some(k) = around.min_by(|a, b| area(&out[*a][0]).total_cmp(&area(&out[*b][0]))) {
            out[k].push(h);
        }
    }
    out.into_iter().filter_map(Shape::new).collect()
}

struct Nodes {
    at: Vec<P2>,
    grid: HashMap<(i64, i64), Vec<usize>>,
    tol: f64,
}
impl Nodes {
    fn id(&mut self, p: P2) -> usize {
        let cell = [0, 1].map(|k| (p[k] / self.tol).floor() as i64);
        for x in cell[0] - 1..=cell[0] + 1 {
            for y in cell[1] - 1..=cell[1] + 1 {
                let near = |k: &&usize| hypot(self.at[**k][0] - p[0], self.at[**k][1] - p[1]) <= self.tol;
                if let Some(k) = self.grid.get(&(x, y)).and_then(|v| v.iter().find(near)) {
                    return *k;
                }
            }
        }
        self.at.push(p);
        self.grid.entry((cell[0], cell[1])).or_default().push(self.at.len() - 1);
        self.at.len() - 1
    }
}

fn meet(nodes: &mut Nodes, ends: &[[usize; 2]], cuts: &mut [Vec<usize>], i: usize, j: usize) {
    let [a, b, c, d] = [ends[i][0], ends[i][1], ends[j][0], ends[j][1]].map(|k| nodes.at[k]);
    if a[1].min(b[1]) - nodes.tol > c[1].max(d[1]) || c[1].min(d[1]) - nodes.tol > a[1].max(b[1]) {
        return;
    }
    // birinin ucu ötekinin üstünde
    let mut touch = false;
    for (k, e, line) in [(ends[j][0], [a, b], i), (ends[j][1], [a, b], i), (ends[i][0], [c, d], j), (ends[i][1], [c, d], j)] {
        let (p, u) = (nodes.at[k], [e[1][0] - e[0][0], e[1][1] - e[0][1]]);
        let l = u[0] * u[0] + u[1] * u[1];
        let t = ((p[0] - e[0][0]) * u[0] + (p[1] - e[0][1]) * u[1]) / l;
        if (0.0..=1.0).contains(&t) && hypot(e[0][0] + u[0] * t - p[0], e[0][1] + u[1] * t - p[1]) <= nodes.tol {
            cuts[line].push(k);
            touch = true;
        }
    }
    if touch {
        return;
    }
    let (u, v, w) = ([b[0] - a[0], b[1] - a[1]], [d[0] - c[0], d[1] - c[1]], [c[0] - a[0], c[1] - a[1]]);
    let det = u[0] * v[1] - u[1] * v[0];
    if det == 0.0 {
        return;
    }
    let (t, s) = ((w[0] * v[1] - w[1] * v[0]) / det, (w[0] * u[1] - w[1] * u[0]) / det);
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&s) {
        let k = nodes.id([a[0] + u[0] * t, a[1] + u[1] * t]);
        cuts[i].push(k);
        cuts[j].push(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_lines_make_parcels() {
        // 3 × 2 göz; çizgiler gözlerin dışına taşar, biri boşta, birinin ucu 0,5 mm kısa
        let mut l: Vec<[P2; 2]> = (0..4).map(|i| [[i as f64 * 10.0, -2.0], [i as f64 * 10.0, 22.0]]).collect();
        l.extend((0..3).map(|i| [[-1.0, i as f64 * 10.0], [31.0, i as f64 * 10.0]]));
        l.push([[50.0, 0.0], [60.0, 5.0]]);
        l.push([[5.0, 0.0005], [5.0, 10.0]]);
        // bir gözün içinde ada
        let q = [[22.0, 12.0], [26.0, 12.0], [26.0, 16.0], [22.0, 16.0]];
        l.extend((0..4).map(|i| [q[i], q[(i + 1) % 4]]));
        let mut a: Vec<f64> = faces(&l, 0.001).iter().map(|s| (s.area() * 10.0).round() / 10.0).collect();
        a.sort_by(f64::total_cmp);
        assert_eq!(a, [16.0, 50.0, 50.0, 84.0, 100.0, 100.0, 100.0, 100.0]);
    }
}
