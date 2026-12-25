//! Tıklanan yeri çevreleyen kapalı sınır: çizgilerin ağı bütün kesişimlerinden bölünür, tıklanan yüzün çevresi ve içindeki adalar
//! bulunur. Sınır açıksa boşluğun uçları döner.

use crate::index::{grown, Index};
use crate::prims::{dist, inside, El, EMPTY, P2};
use pegax_geom::math::atan2;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::f64::consts::TAU;

/// Bu kadar yakın uçlar birdir, m.
const SAME: f64 = 1e-6;

pub struct Traced {
    /// dış sınır, sonra adalar
    pub loops: Vec<Vec<P2>>,
    /// sınırı oluşturan nesneler
    pub used: Vec<u32>,
}

struct Edge {
    a: usize,
    b: usize,
    el: El,
    id: u32,
}
/// Kenar ve yönü.
type Half = (usize, bool);

#[derive(Default)]
struct Net {
    p: Vec<P2>,
    cells: HashMap<(i64, i64), Vec<usize>>,
    edges: Vec<Edge>,
    /// düğümden çıkanlar, açıya göre
    out: Vec<Vec<Half>>,
}

/// Yayları kirişe bölerek noktalar; son nokta yok.
pub fn flat(el: &El, out: &mut Vec<P2>) {
    let n = if let El::Arc(a) = el { ((a.sweep.abs() / TAU * 120.0).ceil() as usize).max(4) } else { 1 };
    out.extend((0..n).map(|k| el.at(k as f64 / n as f64)));
}
fn area(v: &[P2]) -> f64 {
    let o = v[0];
    let cross = |p: P2, q: P2| (p[0] - o[0]) * (q[1] - o[1]) - (q[0] - o[0]) * (p[1] - o[1]);
    (0..v.len()).map(|i| cross(v[i], v[(i + 1) % v.len()])).sum::<f64>() / 2.0
}

impl Net {
    fn node(&mut self, p: P2) -> usize {
        let cell = |v: f64| (v / (SAME * 100.0)).floor() as i64;
        let (x, y) = (cell(p[0]), cell(p[1]));
        for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
            let list = self.cells.get(&(x + i, y + j)).into_iter().flatten();
            if let Some(k) = list.copied().find(|k| dist(self.p[*k], p) <= SAME) {
                return k;
            }
        }
        self.p.push(p);
        self.cells.entry((x, y)).or_default().push(self.p.len() - 1);
        self.p.len() - 1
    }
    fn new(curves: &[(u32, El)]) -> Net {
        let curves: Vec<&(u32, El)> = curves.iter().filter(|c| c.1.length() > SAME).collect();
        let boxed = |e: &El| {
            let mut b = EMPTY;
            e.grow(&mut b);
            grown(&b, SAME)
        };
        let index: Index = curves.iter().map(|c| boxed(&c.1)).collect();
        let mut net = Net::default();
        let mut known: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for (k, (id, e)) in curves.iter().enumerate() {
            let l = e.length();
            let mut cuts = vec![0.0, 1.0];
            for o in index.query(index.get(k as u32)).into_iter().filter(|o| *o as usize != k) {
                let o = &curves[o as usize].1;
                for (s, t) in e.meets(o) {
                    let near = |t: f64, l: f64| t > -SAME / l && t < 1.0 + SAME / l;
                    if near(s, l) && near(t, o.length()) {
                        cuts.push(s.clamp(0.0, 1.0));
                    }
                }
                // koşut çizgide ve teğette öteki ucun değdiği yer
                for t in [0.0, 1.0] {
                    let p = o.at(t);
                    let s = e.nearest(p);
                    if dist(e.at(s), p) <= SAME {
                        cuts.push(s);
                    }
                }
            }
            if matches!(e, El::Arc(a) if a.full()) {
                // tam çember iki parçadır: tek düğümlü kenar yürünmez
                cuts.extend([0.25, 0.5, 0.75]);
            }
            cuts.sort_by(f64::total_cmp);
            cuts.dedup_by(|a, b| (*a - *b) * l <= SAME);
            for w in cuts.windows(2) {
                let el = e.part(w[0], w[1]);
                let (a, b) = (net.node(el.at(0.0)), net.node(el.at(1.0)));
                if a == b {
                    continue;
                }
                // iki parselin ortak kenarı iki kez çizilmiştir
                let twins = known.entry((a.min(b), a.max(b))).or_default();
                if twins.iter().any(|t| dist(net.edges[*t].el.at(0.5), el.at(0.5)) <= SAME * 10.0) {
                    continue;
                }
                twins.push(net.edges.len());
                net.edges.push(Edge { a, b, el, id: *id });
            }
        }
        net.out = vec![vec![]; net.p.len()];
        for (k, e) in net.edges.iter().enumerate() {
            net.out[e.a].push((k, true));
            net.out[e.b].push((k, false));
        }
        net
    }
    /// Ucu boşta kalan kenarları sırayla ayıklar; ilk boş uçları verir.
    fn prune(&mut self) -> Vec<usize> {
        let loose: Vec<usize> = (0..self.p.len()).filter(|n| self.out[*n].len() == 1).collect();
        let mut stack = loose.clone();
        while let Some(n) = stack.pop() {
            let [(k, fwd)] = self.out[n][..] else { continue };
            let e = &self.edges[k];
            let o = if fwd { e.b } else { e.a };
            self.out[n].clear();
            self.out[o].retain(|h| h.0 != k);
            if self.out[o].len() == 1 {
                stack.push(o);
            }
        }
        loose
    }
    fn sort(&mut self) {
        // düğümden çıkış yönü, eşitlikte eğrilik
        let key = |h: &Half| {
            let e = &self.edges[h.0].el;
            let (t, s) = if h.1 { (0.0, 1.0) } else { (1.0, -1.0) };
            match e {
                El::Seg(a, b) => (atan2((b[1] - a[1]) * s, (b[0] - a[0]) * s), 0.0),
                El::Arc(a) => {
                    let p = a.at(t);
                    let q = a.sweep.signum() * s;
                    (atan2((p[0] - a.c[0]) * q, -(p[1] - a.c[1]) * q), q / a.r)
                }
            }
        };
        let mut out = std::mem::take(&mut self.out);
        for list in &mut out {
            list.sort_by(|a, b| {
                let (x, y) = (key(a), key(b));
                let d = (x.0 - y.0).abs();
                if d < 1e-9 || TAU - d < 1e-9 {
                    x.1.total_cmp(&y.1)
                } else {
                    x.0.total_cmp(&y.0)
                }
            });
        }
        self.out = out;
    }
    /// Yarım kenarın solundaki yüzün çevresi.
    fn walk(&self, from: Half) -> Vec<Half> {
        let mut v = vec![from];
        loop {
            let (k, fwd) = v[v.len() - 1];
            let n = if fwd { self.edges[k].b } else { self.edges[k].a };
            let list = &self.out[n];
            let i = list.iter().position(|h| *h == (k, !fwd)).unwrap_or(0);
            let next = list[(i + list.len() - 1) % list.len()];
            if next == from || v.len() > 2 * self.edges.len() {
                return v;
            }
            v.push(next);
        }
    }
    fn ring(&self, w: &[Half]) -> Vec<P2> {
        let mut v = vec![];
        for (k, fwd) in w {
            let e = &self.edges[*k].el;
            flat(&if *fwd { *e } else { e.part(1.0, 0.0) }, &mut v);
        }
        v
    }
    /// Bağlı parçaların numarası; boşta düğüm `usize::MAX`.
    fn parts(&self) -> Vec<usize> {
        let mut of = vec![usize::MAX; self.p.len()];
        let mut n = 0;
        for start in 0..of.len() {
            if of[start] != usize::MAX || self.out[start].is_empty() {
                continue;
            }
            let mut stack = vec![start];
            while let Some(p) = stack.pop() {
                if std::mem::replace(&mut of[p], n) == n {
                    continue;
                }
                stack.extend(
                    self.out[p].iter().map(|(k, fwd)| if *fwd { self.edges[*k].b } else { self.edges[*k].a }).filter(|q| of[*q] != n),
                );
            }
            n += 1;
        }
        of
    }
}

/// `seed`'i çevreleyen sınır. Bulunmazsa kapatılınca sınırı tamamlayan boşluklar; o da yoksa birbirine en yakın boş uçlar.
pub fn trace(curves: &[(u32, El)], seed: P2) -> Result<Traced, Vec<P2>> {
    attempt(curves, seed).map_err(|ends| needed(curves, seed, &ends).unwrap_or(ends))
}
/// Boş uç çiftlerinden sınırın kapanması için gerekenler: en yakınlar sırayla eklenir, sonra gereksizler çıkarılır.
fn needed(curves: &[(u32, El)], seed: P2, ends: &[P2]) -> Option<Vec<P2>> {
    let closes = |pairs: &[[P2; 2]]| {
        let mut all = curves.to_vec();
        all.extend(pairs.iter().map(|p| (u32::MAX, El::Seg(p[0], p[1]))));
        attempt(&all, seed).is_ok()
    };
    let pairs: Vec<[P2; 2]> = ends.as_chunks::<2>().0.to_vec();
    let n = (1..=pairs.len()).find(|n| closes(&pairs[..*n]))?;
    let mut kept = pairs[..n].to_vec();
    let mut i = 0;
    while i < kept.len() {
        let p = kept.remove(i);
        if !closes(&kept) {
            kept.insert(i, p);
            i += 1;
        }
    }
    Some(kept.into_iter().flatten().collect())
}
fn attempt(curves: &[(u32, El)], seed: P2) -> Result<Traced, Vec<P2>> {
    let mut net = Net::new(curves);
    let loose = net.prune();
    net.sort();
    let part = net.parts();
    let mut passed = BTreeSet::new();
    // eksenlere koşut olmayan ışın: köşeye denk gelmez
    let ray = El::Seg(seed, [seed[0] + 0.836_207, seed[1] + 0.548_417]);
    let outer = loop {
        let mut best: Option<(f64, usize)> = None;
        for (k, e) in net.edges.iter().enumerate() {
            if part[e.a] == usize::MAX || net.out[e.a].iter().all(|h| h.0 != k) || passed.contains(&part[e.a]) {
                continue;
            }
            for (s, t) in ray.meets(&e.el) {
                if s > 0.0 && (0.0..=1.0).contains(&t) && best.is_none_or(|b| s < b.0) {
                    best = Some((s, k));
                }
            }
        }
        let Some((s, k)) = best else { return Err(gaps(&net, &loose, seed)) };
        // tohum hangi yanda: ışının vardığı yerdeki yöne göre
        let e = &net.edges[k];
        let p = ray.at(s);
        let left = match e.el {
            El::Seg(a, b) => (b[0] - a[0]) * (seed[1] - a[1]) - (b[1] - a[1]) * (seed[0] - a[0]) > 0.0,
            El::Arc(a) => {
                let out = (seed[0] - p[0]) * (p[0] - a.c[0]) + (seed[1] - p[1]) * (p[1] - a.c[1]) > 0.0;
                out != (a.sweep > 0.0)
            }
        };
        let w = net.walk((k, left));
        if area(&net.ring(&w)) > 0.0 {
            break w;
        }
        // ışın önce bir adaya çarptı
        passed.insert(part[e.a]);
    };
    let ring = net.ring(&outer);
    let own = part[net.edges[outer[0].0].a];
    let mut used: BTreeSet<u32> = outer.iter().map(|h| net.edges[h.0].id).collect();
    // içerideki her bağlı parçanın dış çevresi adadır
    let mut islands: Vec<(Vec<P2>, Vec<u32>)> = vec![];
    let mut seen = BTreeSet::from([own]);
    for n in 0..net.p.len() {
        if part[n] == usize::MAX || seen.contains(&part[n]) || !inside(&ring, net.p[n]) {
            continue;
        }
        seen.insert(part[n]);
        let mut done: BTreeSet<Half> = BTreeSet::new();
        for (k, e) in net.edges.iter().enumerate().filter(|(_, e)| part[e.a] == part[n]) {
            for h in [(k, true), (k, false)] {
                if net.out[e.a].iter().all(|x| x.0 != k) || done.contains(&h) {
                    continue;
                }
                let w = net.walk(h);
                done.extend(&w);
                let r = net.ring(&w);
                if area(&r) < 0.0 {
                    islands.push((r, w.iter().map(|h| net.edges[h.0].id).collect()));
                }
            }
        }
    }
    let mut loops = vec![ring];
    for (i, (r, ids)) in islands.iter().enumerate() {
        // adanın içindeki ada sınır değildir
        if !islands.iter().enumerate().any(|(j, o)| i != j && inside(&o.0, r[0])) {
            loops.push(r.clone());
            used.extend(ids);
        }
    }
    Ok(Traced { loops, used: used.into_iter().collect() })
}

/// Boş uçlar, en yakın eşleriyle; en çok sekiz çift.
fn gaps(net: &Net, loose: &[usize], seed: P2) -> Vec<P2> {
    let mut pairs: Vec<(f64, usize, usize)> = vec![];
    for a in loose.iter().take(2000) {
        let near = loose.iter().filter(|b| *b != a).map(|b| (dist(net.p[*a], net.p[*b]), *b)).min_by(|x, y| x.0.total_cmp(&y.0));
        if let Some((d, b)) = near.filter(|n| n.1 > *a || loose.len() == 2) {
            pairs.push((d + dist(seed, net.p[*a]) * 1e-3, *a, b));
        }
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    pairs.dedup_by(|a, b| (a.1, a.2) == (b.2, b.1));
    pairs.iter().take(8).flat_map(|p| [net.p[p.1], net.p[p.2]]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prims::Arc;

    fn chain(id: u32, p: &[P2]) -> Vec<(u32, El)> {
        p.windows(2).map(|w| (id, El::Seg(w[0], w[1]))).collect()
    }

    /// Kareye değmeyen iki çizginin uçları boşluk sayılmaz.
    #[test]
    fn only_the_needed_gap() {
        let mut c = chain(1, &[[9.2, 0.0], [0.0, 0.0], [0.0, 10.0], [10.0, 10.0], [10.0, 0.0]]);
        c.extend(chain(2, &[[12.0, 1.0], [30.0, 1.0]]));
        c.extend(chain(3, &[[12.1, 1.0], [12.1, -9.0]]));
        assert_eq!(trace(&c, [5.0, 5.0]).err().unwrap().len(), 2);
    }

    /// Çaprazlama uzayan dört çizginin ortası, içindeki daire ada olarak; alanlar elle.
    #[test]
    fn crossing_lines_and_island() {
        let mut c = chain(1, &[[-5.0, 0.0], [15.0, 0.0]]);
        c.extend(chain(2, &[[10.0, -5.0], [10.0, 15.0]]));
        c.extend(chain(3, &[[15.0, 10.0], [-5.0, 10.0]]));
        c.extend(chain(4, &[[0.0, 15.0], [0.0, -5.0]]));
        c.push((5, El::Arc(Arc { c: [5.0, 5.0], r: 2.0, start: 0.0, sweep: TAU })));
        // adanın içindeki kare sınır değildir
        c.extend(chain(6, &[[4.5, 4.5], [5.5, 4.5], [5.5, 5.5], [4.5, 5.5], [4.5, 4.5]]));
        for seed in [[1.0, 1.0], [1.0, 5.0], [9.0, 9.5]] {
            let t = trace(&c, seed).ok().unwrap();
            assert_eq!(t.used, [1, 2, 3, 4, 5]);
            assert_eq!(t.loops.len(), 2);
            assert!((area(&t.loops[0]) - 100.0).abs() < 1e-9);
            assert!((area(&t.loops[1]).abs() - TAU * 2.0).abs() < 0.01);
        }
        let t = trace(&c, [3.5, 5.0]).ok().unwrap();
        assert_eq!((t.used, t.loops.len()), (vec![5, 6], 2));
        assert!(trace(&c, [12.0, 12.0]).is_err());
    }

    /// Açık sınır: boşluğun iki ucu.
    #[test]
    fn gap() {
        let mut c = chain(1, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.2]]);
        let mut ends = trace(&c, [5.0, 5.0]).err().unwrap();
        ends.sort_by(|a, b| a[1].total_cmp(&b[1]));
        assert_eq!(ends, [[0.0, 0.0], [0.0, 0.2]]);
        c.extend(chain(2, &[[0.0, 0.0], [0.0, 0.2]]));
        assert!(trace(&c, [5.0, 5.0]).is_ok());
    }

    /// Ortak kenarı iki kez çizilmiş komşu parseller; yarım daireyle kapanan sınır.
    #[test]
    fn twice_drawn_edge() {
        let mut c = chain(1, &[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.0]]);
        c.extend(chain(2, &[[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0], [10.0, 0.0]]));
        c.push((3, El::Arc(Arc { c: [20.0, 5.0], r: 5.0, start: -TAU / 4.0, sweep: TAU / 2.0 })));
        for (seed, a) in [([1.0, 5.0], 100.0), ([19.0, 5.0], 100.0), ([22.0, 5.0], TAU * 6.25)] {
            let t = trace(&c, seed).ok().unwrap();
            assert!((area(&t.loops[0]) - a).abs() < 0.03, "{a}");
        }
    }
}
