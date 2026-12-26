//! Delaunay üçgenlemesi (tarama-kabuk) ve kırıklık hatları (Sloan). Şartname: `SurfaceCore.kt` › `Delaunay`.
//!
//! Yarım kenar düzeni: `e` kenarı `tri[e]` → `tri[next(e)]`; `he[e]` karşı yarım kenar (kabukta [`NONE`]).

use std::collections::VecDeque;

const NONE: usize = usize::MAX;
const STACK: usize = 1024;

pub struct Delaunay {
    px: Vec<f64>,
    py: Vec<f64>,
    /// köşe indisleri, saat yönünün tersine
    pub tri: Vec<usize>,
    he: Vec<usize>,
    /// kırıklık hattı olan yarım kenarlar
    fixed: Vec<bool>,
    /// köşeden çıkan bir yarım kenar
    v_edge: Vec<usize>,
    hull: Hull,
}

/// Taramanın kabuğu.
#[derive(Default)]
struct Hull {
    prev: Vec<usize>,
    next: Vec<usize>,
    tri: Vec<usize>,
    hash: Vec<usize>,
    start: usize,
    center: [f64; 2],
}

impl Hull {
    fn key(&self, x: f64, y: f64) -> usize {
        let (dx, dy) = (x - self.center[0], y - self.center[1]);
        let p = dx / (dx.abs() + dy.abs());
        let angle = if dy > 0.0 { 3.0 - p } else { 1.0 + p } / 4.0;
        let n = self.hash.len() as i32;
        ((angle * n as f64).floor() as i32).rem_euclid(n) as usize
    }
}

fn next(e: usize) -> usize {
    if e % 3 == 2 {
        e - 2
    } else {
        e + 1
    }
}
fn prev(e: usize) -> usize {
    if e % 3 == 0 {
        e + 2
    } else {
        e - 1
    }
}

/// Tam doğrusal noktalar (sıklaştırılmış sınır, düz hat ölçümleri) taramada belirsizlik yaratır: topoloji için noktalar
/// ±1 µm sabit (tekrarlanabilir) sarsıntıyla kaydırılır; gerçek koordinatlar değişmez.
fn jitter(i: usize, s: i64) -> f64 {
    let h = (i as i64).wrapping_mul(2654435761).wrapping_add(s * 40503) & 0xffff_ffff;
    let h = (h ^ (h >> 15)).wrapping_mul(2246822519) & 0xffff_ffff;
    (h % 2001 - 1000) as f64 * 1e-9
}

fn orient(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Çevrel merkezin `a`'ya göre yeri.
fn circumcenter(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> [f64; 2] {
    let (dx, dy, ex, ey) = (b[0] - a[0], b[1] - a[1], c[0] - a[0], c[1] - a[1]);
    let (bl, cl, dd) = (dx * dx + dy * dy, ex * ex + ey * ey, 0.5 / (dx * ey - dy * ex));
    [(ey * bl - dy * cl) * dd, (dx * cl - ex * bl) * dd]
}

impl Delaunay {
    /// Aynı yere (1 mm) düşen noktalar önceden ayıklanmış olmalıdır. Bütün noktalar doğrusalsa üçgen çıkmaz.
    pub fn new(x: &[f64], y: &[f64]) -> Delaunay {
        let center = |v: &[f64]| {
            let (a, b) = v.iter().fold((f64::MAX, -f64::MAX), |(a, b), v| (a.min(*v), b.max(*v)));
            if v.is_empty() {
                0.0
            } else {
                (a + b) / 2.0
            }
        };
        let local = |v: &[f64], s: i64| {
            let o = center(v);
            v.iter().enumerate().map(|(i, v)| v - o + jitter(i, s)).collect::<Vec<_>>()
        };
        let n = x.len();
        let mut d =
            Delaunay { px: local(x, 1), py: local(y, 7), tri: vec![], he: vec![], fixed: vec![], v_edge: vec![], hull: Hull::default() };
        if n >= 3 {
            d.build(n);
        }
        d.hull = Hull::default();
        d.fixed = vec![false; d.tri.len()];
        d
    }

    fn p(&self, i: usize) -> [f64; 2] {
        [self.px[i], self.py[i]]
    }
    fn orient_i(&self, a: usize, b: usize, c: usize) -> f64 {
        orient(self.p(a), self.p(b), self.p(c))
    }

    /// p, saat yönü tersine sıralı (a, b, c) üçgeninin çevrel çemberinin içinde mi.
    fn in_circle(&self, a: usize, b: usize, c: usize, p: usize) -> bool {
        let o = self.p(p);
        let r = |i: usize| [self.px[i] - o[0], self.py[i] - o[1]];
        let ([dx, dy], [ex, ey], [fx, fy]) = (r(a), r(b), r(c));
        let (ap, bp, cp) = (dx * dx + dy * dy, ex * ex + ey * ey, fx * fx + fy * fy);
        dx * (ey * cp - bp * fy) - dy * (ex * cp - bp * fx) + ap * (ex * fy - ey * fx) > 0.0
    }

    /// `f` değeri en küçük olan ilk nokta.
    fn argmin(&self, n: usize, f: impl Fn([f64; 2]) -> Option<f64>, skip: [usize; 2]) -> Option<usize> {
        let (mut best, mut at) = (f64::MAX, None);
        for i in (0..n).filter(|i| !skip.contains(i)) {
            if let Some(v) = f(self.p(i)).filter(|v| *v < best) {
                (best, at) = (v, Some(i));
            }
        }
        at
    }

    fn build(&mut self, n: usize) {
        let range = |v: &[f64]| v.iter().fold((f64::MAX, -f64::MAX), |(a, b), v| (a.min(*v), b.max(*v)));
        let ((x0, x1), (y0, y1)) = (range(&self.px), range(&self.py));
        let mid = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
        let dist2 = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]);
        let Some(i0) = self.argmin(n, |p| Some(dist2(p, mid)), [NONE; 2]) else { return };
        let a = self.p(i0);
        let Some(mut i1) = self.argmin(n, |p| Some(dist2(p, a)).filter(|d| *d > 0.0), [i0, NONE]) else { return };
        let b = self.p(i1);
        let radius2 = |p| {
            let c = circumcenter(a, b, p);
            Some(c[0] * c[0] + c[1] * c[1])
        };
        let Some(mut i2) = self.argmin(n, radius2, [i0, i1]) else { return };
        if self.orient_i(i0, i1, i2) < 0.0 {
            std::mem::swap(&mut i1, &mut i2);
        }
        let c = circumcenter(a, self.p(i1), self.p(i2));
        let center = [a[0] + c[0], a[1] + c[1]];
        let dist: Vec<f64> = (0..n).map(|i| dist2(self.p(i), center)).collect();
        let mut ids: Vec<usize> = (0..n).collect();
        ids.sort_by(|p, q| dist[*p].total_cmp(&dist[*q]));

        let size = ((n as f64).sqrt().ceil() as usize).max(1);
        self.hull = Hull { prev: vec![0; n], next: vec![0; n], tri: vec![0; n], hash: vec![NONE; size], start: i0, center };
        for (k, (v, w)) in [(i0, i1), (i1, i2), (i2, i0)].into_iter().enumerate() {
            self.hull.next[v] = w;
            self.hull.prev[w] = v;
            self.hull.tri[v] = k;
            let key = self.hull.key(self.px[v], self.py[v]);
            self.hull.hash[key] = v;
        }
        self.tri.reserve(6 * n);
        self.he.reserve(6 * n);
        self.add(i0, i1, i2, NONE, NONE, NONE);

        let mut last = [0.0; 2];
        for (k, &i) in ids.iter().enumerate() {
            let p = self.p(i);
            if k > 0 && (p[0] - last[0]).abs() <= 1e-9 && (p[1] - last[1]).abs() <= 1e-9 {
                continue;
            }
            last = p;
            if i != i0 && i != i1 && i != i2 {
                self.sweep(i);
            }
        }
        self.insert_missing(n);
    }

    /// Kabuğun dışındaki noktayı, gördüğü kabuk kenarlarına bağlar.
    fn sweep(&mut self, i: usize) {
        let p = self.p(i);
        let eps = -1e-12 * (1.0 + p[0].abs() + p[1].abs());
        let h = &self.hull;
        let (key, size) = (h.key(p[0], p[1]), h.hash.len());
        let live = |s: &usize| *s != NONE && *s != h.next[*s];
        let first = (0..size).map(|j| h.hash[(key + j) % size]).find(live).unwrap_or(h.start);
        let start = h.prev[first];
        let mut e = start;
        // görünür kabuk kenarı: nokta kenarın dışında (sağında)
        while orient(self.p(e), self.p(h.next[e]), p) >= eps {
            e = h.next[e];
            if e == start {
                return;
            }
        }
        let mut t = self.add(e, i, self.hull.next[e], NONE, NONE, self.hull.tri[e]);
        self.hull.tri[i] = self.legalize(t + 2);
        self.hull.tri[e] = t;
        let mut nn = self.hull.next[e];
        let mut q = self.hull.next[nn];
        while orient(self.p(nn), self.p(q), p) < eps {
            t = self.add(nn, i, q, self.hull.tri[i], NONE, self.hull.tri[nn]);
            self.hull.tri[i] = self.legalize(t + 2);
            self.hull.next[nn] = nn;
            nn = q;
            q = self.hull.next[nn];
        }
        if e == start {
            q = self.hull.prev[e];
            while orient(self.p(q), self.p(e), p) < eps {
                t = self.add(q, i, e, NONE, self.hull.tri[e], self.hull.tri[q]);
                self.legalize(t + 2);
                self.hull.tri[q] = t;
                self.hull.next[e] = e;
                e = q;
                q = self.hull.prev[e];
            }
        }
        let pe = self.p(e);
        let h = &mut self.hull;
        h.start = e;
        h.prev[i] = e;
        h.next[e] = i;
        h.prev[nn] = i;
        h.next[i] = nn;
        let (ki, ke) = (h.key(p[0], p[1]), h.key(pe[0], pe[1]));
        h.hash[ki] = i;
        h.hash[ke] = e;
    }

    /// Kabuk kenarıyla tam doğrusal düşüp atlanan noktalar sonradan eklenir: içine düştüğü üçgen 3'e, üstünde olduğu kenar
    /// 2/4'e bölünür.
    fn insert_missing(&mut self, n: usize) {
        let mut used = vec![false; n];
        self.tri.iter().for_each(|v| used[*v] = true);
        (0..n).filter(|p| !used[*p]).for_each(|p| self.insert(p));
    }

    fn insert(&mut self, i: usize) {
        let p = self.p(i);
        'tri: for t0 in (0..self.tri.len()).step_by(3) {
            let mut on_edge = None;
            for e in t0..t0 + 3 {
                let (a, b) = (self.p(self.tri[e]), self.p(self.tri[next(e)]));
                let o = orient(a, b, p);
                let l2 = (b[0] - a[0]) * (b[0] - a[0]) + (b[1] - a[1]) * (b[1] - a[1]);
                if o.abs() <= 1e-10 * l2 {
                    on_edge = Some(e);
                } else if o < 0.0 {
                    continue 'tri;
                }
            }
            let a = self.p(self.tri[t0]);
            if (a[0] - p[0]) * (a[0] - p[0]) + (a[1] - p[1]) * (a[1] - p[1]) < 1e-18 {
                return; // aynı nokta
            }
            return match on_edge {
                Some(e) => self.split_edge(e, i),
                None => self.split_triangle(t0, i),
            };
        }
    }

    fn split_triangle(&mut self, t0: usize, p: usize) {
        let (a, b, c) = (self.tri[t0], self.tri[t0 + 1], self.tri[t0 + 2]);
        let (hab, hbc, hca) = (self.he[t0], self.he[t0 + 1], self.he[t0 + 2]);
        self.tri[t0 + 2] = p;
        let t2 = self.add(b, c, p, hbc, NONE, NONE);
        let t3 = self.add(c, a, p, hca, NONE, NONE);
        self.link(t0, hab);
        self.link(t0 + 1, t2 + 2);
        self.link(t0 + 2, t3 + 1);
        self.link(t2 + 1, t3 + 2);
        for e in [t0, t2, t3] {
            self.legalize(e);
        }
    }

    fn split_edge(&mut self, e: usize, p: usize) {
        let t0 = e - e % 3;
        let (e1, e2) = (next(e), prev(e));
        let (a, b, c) = (self.tri[e], self.tri[e1], self.tri[e2]);
        let (hbc, hca) = (self.he[e1], self.he[e2]);
        let f = self.he[e];
        let other = (f != NONE).then(|| (f - f % 3, self.tri[prev(f)], self.he[next(f)], self.he[prev(f)]));
        self.tri[t0..t0 + 3].copy_from_slice(&[a, p, c]);
        let t2 = self.add(p, b, c, NONE, hbc, NONE);
        self.link(t0 + 1, t2 + 2);
        self.link(t0 + 2, hca);
        if let Some((u0, d, had, hdb)) = other {
            self.tri[u0..u0 + 3].copy_from_slice(&[b, p, d]);
            let u2 = self.add(p, a, d, NONE, had, NONE);
            self.link(t0, u2);
            self.link(t2, u0);
            self.link(u0 + 1, u2 + 2);
            self.link(u0 + 2, hdb);
            for e in [t0 + 2, t2 + 1, u0 + 2, u2 + 1] {
                self.legalize(e);
            }
        } else {
            self.link(t0, NONE);
            self.link(t2, NONE);
            self.legalize(t0 + 2);
            self.legalize(t2 + 1);
        }
    }

    fn link(&mut self, a: usize, b: usize) {
        self.he[a] = b;
        if b != NONE {
            self.he[b] = a;
        }
    }

    fn add(&mut self, i0: usize, i1: usize, i2: usize, a: usize, b: usize, c: usize) -> usize {
        let t = self.tri.len();
        self.tri.extend([i0, i1, i2]);
        self.he.extend([NONE; 3]);
        self.link(t, a);
        self.link(t + 1, b);
        self.link(t + 2, c);
        t
    }

    /// Kenarın iki yanındaki dörtgenin köşeleri: karşı köşe, kenarın iki ucu, öbür karşı köşe.
    fn quad(&self, a: usize, b: usize) -> [usize; 4] {
        [self.tri[prev(a)], self.tri[a], self.tri[next(a)], self.tri[prev(b)]]
    }

    fn legalize(&mut self, a0: usize) -> usize {
        let mut a = a0;
        let mut stack: Vec<usize> = vec![];
        loop {
            let b = self.he[a];
            let ar = prev(a);
            if b != NONE {
                let [p0, pr, pl, p1] = self.quad(a, b);
                if self.in_circle(p0, pr, pl, p1) {
                    let bl = prev(b);
                    self.tri[a] = p1;
                    self.tri[b] = p0;
                    let hbl = self.he[bl];
                    if hbl == NONE {
                        let mut e = self.hull.start;
                        loop {
                            if self.hull.tri[e] == bl {
                                self.hull.tri[e] = a;
                                break;
                            }
                            e = self.hull.prev[e];
                            if e == self.hull.start {
                                break;
                            }
                        }
                    }
                    self.link(a, hbl);
                    self.link(b, self.he[ar]);
                    self.link(ar, bl);
                    if stack.len() < STACK {
                        stack.push(next(b));
                    }
                    continue;
                }
            }
            match stack.pop() {
                Some(e) => a = e,
                None => return ar,
            }
        }
    }

    // --- kırıklık hatları

    /// Köşeden çıkan yarım kenarlarda koşulu sağlayan ilki. Kabukta iki yöne de gezilir.
    fn around(&self, v: usize, mut f: impl FnMut(usize) -> bool) -> Option<usize> {
        let s = self.v_edge[v];
        if s == NONE {
            return None;
        }
        let mut e = s;
        loop {
            if f(e) {
                return Some(e);
            }
            let t = self.he[prev(e)];
            if t == NONE {
                break;
            }
            e = t;
            if e == s {
                return None;
            }
        }
        // kabuk: öbür yöne
        e = s;
        loop {
            let t = self.he[e];
            if t == NONE {
                return None;
            }
            e = next(t);
            if e == s {
                return None;
            }
            if f(e) {
                return Some(e);
            }
        }
    }

    /// u–v kenarının yarım kenarlarından biri.
    fn find_edge(&self, u: usize, v: usize) -> Option<usize> {
        self.around(u, |e| self.tri[next(e)] == v).or_else(|| self.around(v, |e| self.tri[next(e)] == u))
    }

    fn fix(&mut self, e: usize) {
        self.fixed[e] = true;
        if self.he[e] != NONE {
            let h = self.he[e];
            self.fixed[h] = true;
        }
    }

    fn flip(&mut self, a: usize) {
        let b = self.he[a];
        let (al, ar, bl, br) = (next(a), prev(a), prev(b), next(b));
        let [p0, pr, pl, p1] = self.quad(a, b);
        self.tri[a] = p1;
        self.tri[b] = p0;
        let (hbl, har) = (self.he[bl], self.he[ar]);
        let (fbl, far) = (self.fixed[bl], self.fixed[ar]);
        self.link(a, hbl);
        self.link(b, har);
        self.link(ar, bl);
        self.fixed[a] = fbl;
        self.fixed[b] = far;
        self.fixed[ar] = false;
        self.fixed[bl] = false;
        self.v_edge[pr] = br;
        self.v_edge[pl] = al;
        self.v_edge[p0] = ar;
        self.v_edge[p1] = a;
    }

    /// Dörtgen dışbükey mi: kenarın uçları öbür köşegenin iki yanında.
    fn convex(&self, [p0, pr, pl, p1]: [usize; 4]) -> bool {
        self.orient_i(p0, p1, pr) * self.orient_i(p0, p1, pl) < 0.0
    }

    /// ab ile cd uçları dışında kesişiyor mu.
    fn crosses(&self, a: usize, b: usize, c: usize, d: usize) -> bool {
        self.orient_i(a, b, c) * self.orient_i(a, b, d) < 0.0 && self.orient_i(c, d, a) * self.orient_i(c, d, b) < 0.0
    }

    /// Hattın v yönünde ne ile karşılaştığı: üstündeki köşe ya da kestiği kenarlar; `None`: yol yok ya da başka hatla kesişiyor.
    fn trace(&self, u: usize, v: usize) -> Option<Trace> {
        let (pu, pv) = (self.p(u), self.p(v));
        let dist2 = |p: [f64; 2]| (p[0] - pu[0]) * (p[0] - pu[0]) + (p[1] - pu[1]) * (p[1] - pu[1]);
        // doğrusallık toleransı |uv|² ile ölçekli (sıklaştırılmış sınır noktaları tam doğru üzerindedir)
        let l2 = dist2(pv);
        let eps = 1e-9 * l2;
        let side = |w: usize| {
            let o = self.orient_i(u, v, w);
            if o.abs() <= eps * (dist2(self.p(w)) / l2).sqrt().max(1.0) {
                0
            } else if o < 0.0 {
                -1
            } else {
                1
            }
        };
        let between = |w: usize| {
            let p = self.p(w);
            let t = (pv[0] - pu[0]) * (p[0] - pu[0]) + (pv[1] - pu[1]) * (p[1] - pu[1]);
            t > 0.0 && t < l2
        };
        let mut split = None;
        // a sağda, b solda (saat yönü tersi u,a,b üçgeni): karşı kenar ileride
        let first = self.around(u, |e| {
            let (a, b) = (self.tri[next(e)], self.tri[prev(e)]);
            let (sa, sb) = (side(a), side(b));
            split = if sa == 0 && between(a) {
                Some(a)
            } else if sb == 0 && between(b) {
                Some(b)
            } else {
                None
            };
            split.is_some() || sa < 0 && sb > 0
        })?;
        if let Some(w) = split {
            return Some(Trace::Vertex(w));
        }
        let mut e = next(first);
        let mut crossing = vec![];
        loop {
            if self.fixed[e] {
                return None; // iki kırıklık hattı kesişiyor
            }
            crossing.push((self.tri[e], self.tri[next(e)]));
            let t = self.he[e];
            if t == NONE || crossing.len() > self.px.len() * 4 {
                return None;
            }
            let w = self.tri[prev(t)];
            if w == v {
                return Some(Trace::Edges(crossing));
            }
            e = match side(w) {
                0 => return between(w).then_some(Trace::Vertex(w)),
                -1 => prev(t),
                _ => next(t),
            };
        }
    }

    /// Kırıklık hatları (köşe çiftleri). Kenar varsa işaretlenir; yoksa kesen kenarlar çevrilerek oluşturulur. Yol üstündeki
    /// köşede hat bölünür. Sonunda kısıtsız kenarlarda Delaunay koşulu yeniden sağlanır. Eklenemeyen hat sayısını döndürür.
    pub fn constrain(&mut self, edges: &[[usize; 2]]) -> usize {
        if self.tri.is_empty() {
            return edges.len();
        }
        let n = self.px.len();
        self.v_edge = vec![NONE; n];
        for (e, v) in self.tri.iter().enumerate() {
            self.v_edge[*v] = e;
        }
        let mut failed = 0;
        let mut work: VecDeque<[usize; 2]> = edges.iter().copied().collect();
        let mut touched = vec![];
        for _ in 0..=edges.len() * 8 + 1000 {
            let Some([u, v]) = work.pop_front() else { break };
            if u == v || u >= n || v >= n {
                continue;
            }
            if let Some(e) = self.find_edge(u, v) {
                self.fix(e);
                continue;
            }
            match self.trace(u, v) {
                Some(Trace::Vertex(w)) => {
                    work.push_front([w, v]);
                    work.push_front([u, w]);
                }
                Some(Trace::Edges(crossing)) => failed += !self.carve(u, v, crossing, &mut touched) as usize,
                None => failed += 1,
            }
        }
        self.restore(touched);
        failed
    }

    /// Sloan: kesen kenarları (köşe çiftleri; çevirme yarım kenarların yerini değiştirir) u–v ortaya çıkana dek çevirir.
    fn carve(&mut self, u: usize, v: usize, crossing: Vec<(usize, usize)>, touched: &mut Vec<usize>) -> bool {
        let limit = crossing.len() * 50 + 100;
        let mut queue = VecDeque::from(crossing);
        for _ in 0..limit {
            let Some(key) = queue.pop_front() else { break };
            let Some(a) = self.find_edge(key.0, key.1).filter(|a| self.he[*a] != NONE) else { continue };
            if !self.convex(self.quad(a, self.he[a])) {
                queue.push_back(key);
                continue;
            }
            self.flip(a);
            let ar = prev(a);
            let (q0, q1) = (self.tri[ar], self.tri[next(ar)]);
            if (q0, q1) == (u, v) || (q0, q1) == (v, u) {
                self.fix(ar);
            } else if self.crosses(u, v, q0, q1) {
                queue.push_back((q0, q1));
            } else {
                touched.push(ar);
            }
        }
        let e = self.find_edge(u, v);
        if let Some(e) = e {
            self.fix(e);
        }
        e.is_some()
    }

    fn restore(&mut self, touched: Vec<usize>) {
        self.repair(touched.into_iter());
        for _ in 1..20 {
            if !self.repair(0..self.tri.len()) {
                break;
            }
        }
    }

    fn repair(&mut self, edges: impl Iterator<Item = usize>) -> bool {
        let mut changed = false;
        for a in edges {
            let b = self.he[a];
            if b == NONE || self.fixed[a] {
                continue;
            }
            let q = self.quad(a, b);
            if self.in_circle(q[0], q[1], q[2], q[3]) && self.convex(q) {
                self.flip(a);
                changed = true;
            }
        }
        changed
    }

    /// Kırıklık hattı olan kenarlar (köşe çiftleri, her biri bir kez).
    pub fn fixed_edges(&self) -> Vec<[usize; 2]> {
        let once = |e: &usize| self.fixed[*e] && (self.he[*e] == NONE || *e < self.he[*e]);
        (0..self.tri.len()).filter(once).map(|e| [self.tri[e], self.tri[next(e)]]).collect()
    }
}

enum Trace {
    Vertex(usize),
    Edges(Vec<(usize, usize)>),
}
