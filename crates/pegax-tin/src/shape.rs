//! Yüzeyin biçimini değiştiren işler: sınırla kesme, üst üste koyma, nokta ve üçgen ekleme, taşıma, sadeleştirme; eğri yumuşatma ve
//! su yolu. Kesim kesindir: kalan parçanın geometrisi değişmez.

use crate::analysis::Contour;
use crate::delaunay::Delaunay;
use crate::repair::{smallest, Fixed};
use crate::surface::{in_polygon, nearest_vertex, remove_vertex, triangle_at, Surface};
use crate::{prism, Tin};
use pegax_geom::math::hypot;
use std::collections::{HashMap, HashSet};

type P2 = [f64; 2];
type P3 = [f64; 3];
/// Bundan yakın noktalar aynı köşedir, m.
const SAME: f64 = 1e-6;

fn cross(a: P2, b: P2, p: P2) -> f64 {
    (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
}
fn mid(p: [P2; 3]) -> P2 {
    [0, 1].map(|k| (p[0][k] + p[1][k] + p[2][k]) / 3.0)
}
fn xy(s: &Surface, v: u32) -> P2 {
    [s.x[v as usize], s.y[v as usize]]
}
fn push(s: &mut Surface, p: P3) -> u32 {
    s.x.push(p[0]);
    s.y.push(p[1]);
    s.z.push(p[2]);
    s.x.len() as u32 - 1
}
/// Üçgenin düzlemindeki kot.
fn plane(p: [P3; 3], q: P2) -> f64 {
    let f = p.map(|v| [v[0], v[1]]);
    let d = cross(f[0], f[1], f[2]);
    let (a, b) = (cross(f[1], f[2], q) / d, cross(f[2], f[0], q) / d);
    a * p[0][2] + b * p[1][2] + (1.0 - a - b) * p[2][2]
}
/// Dış kenarlar (yönlü).
pub fn rim(s: &Surface) -> Vec<[u32; 2]> {
    let mut n: HashMap<[u32; 2], (u32, [u32; 2])> = HashMap::with_capacity(s.tri.len() * 2);
    for t in &s.tri {
        for j in 0..3 {
            let (a, b) = (t[j], t[(j + 1) % 3]);
            n.entry([a.min(b), a.max(b)]).or_insert((0, [a, b])).0 += 1;
        }
    }
    let mut out: Vec<[u32; 2]> = n.into_values().filter(|v| v.0 == 1).map(|v| v.1).collect();
    out.sort_unstable();
    out
}

/// Halkanın içinde (`inside`) ya da dışında kalan kısım; kesilen üçgenler halka boyunca bölünür.
pub fn clip(s: &Surface, ring: &[P2], inside: bool) -> Surface {
    let s = split(s, ring);
    s.keep(|t| in_ring(ring, mid(s.tri[t].map(|v| xy(&s, v)))) == inside)
}
fn in_ring(ring: &[P2], p: P2) -> bool {
    in_polygon(ring, p[0], p[1])
}
/// Üçgenleri halkanın kenarları boyunca böler; yüzeyin geometrisi aynı kalır.
fn split(s: &Surface, ring: &[P2]) -> Surface {
    if ring.len() < 3 {
        return s.clone();
    }
    let n = ring.len();
    let sides: Vec<[P2; 2]> = (0..n).map(|i| [ring[i], ring[(i + 1) % n]]).filter(|e| e[0] != e[1]).collect();
    let bounds = |p: &[P2]| {
        let f = |k: usize| p.iter().map(|q| q[k]).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(v), r.1.max(v)));
        [f(0), f(1)]
    };
    let apart = |a: &[(f64, f64); 2], b: &[(f64, f64); 2]| (0..2).any(|k| a[k].1 < b[k].0 - SAME || b[k].1 < a[k].0 - SAME);
    let boxes: Vec<_> = sides.iter().map(|e| bounds(e)).collect();
    let whole = bounds(ring);
    let mut out = s.clone();
    // yeni noktalar yerleriyle: ortak kenarı paylaşan iki üçgen aynı köşeyi bulur
    let mut made: HashMap<[i64; 2], Vec<u32>> = HashMap::new();
    let mut vertex = |out: &mut Surface, t: [u32; 3], p: P2, z: &dyn Fn() -> f64| -> u32 {
        let near = |v: &u32, out: &Surface| hypot(xy(out, *v)[0] - p[0], xy(out, *v)[1] - p[1]) < SAME * 4.0;
        if let Some(v) = t.iter().find(|v| near(v, out)) {
            return *v;
        }
        let c = p.map(|v| (v * 1e4).floor() as i64);
        let old = (0..9).flat_map(|k| made.get(&[c[0] + k % 3 - 1, c[1] + k / 3 - 1]).into_iter().flatten()).find(|v| near(v, out));
        if let Some(v) = old {
            return *v;
        }
        let v = push(out, [p[0], p[1], z()]);
        made.entry(c).or_default().push(v);
        v
    };
    let (mut tri, mut layers) = (vec![], vec![]);
    for (t, c) in s.tri.iter().enumerate() {
        let p = c.map(|v| xy(s, v));
        let b = bounds(&p);
        let hit: Vec<usize> = if apart(&b, &whole) { vec![] } else { (0..sides.len()).filter(|i| !apart(&b, &boxes[*i])).collect() };
        // üçgenin içinden geçen parçalar
        let mut cuts: Vec<[P2; 2]> = vec![];
        for i in hit {
            let [a, b] = sides[i];
            let (mut lo, mut hi) = (0.0f64, 1.0f64);
            for j in 0..3 {
                let (u, v) = (p[j], p[(j + 1) % 3]);
                let l = hypot(v[0] - u[0], v[1] - u[1]);
                let (da, db) = (cross(u, v, a) / l, cross(u, v, b) / l);
                // kenarın üstünden geçen çizgi üçgeni bölmez
                if da < SAME && db < SAME {
                    hi = -1.0;
                } else if da < 0.0 {
                    lo = lo.max(da / (da - db));
                } else if db < 0.0 {
                    hi = hi.min(da / (da - db));
                }
            }
            if hi > lo {
                let at = |t: f64| {
                    if t <= 0.0 {
                        a
                    } else if t >= 1.0 {
                        b
                    } else {
                        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                    }
                };
                cuts.push([at(lo), at(hi)]);
            }
        }
        if cuts.is_empty() {
            tri.push(*c);
            layers.push(s.tri_layer[t]);
            continue;
        }
        let q = c.map(|v| [s.x[v as usize], s.y[v as usize], s.z[v as usize]]);
        // kenardaki nokta tam kenarın üstüne alınır, komşu üçgen de aynı kotu bulur
        let seat = |r: P2| {
            for j in 0..3 {
                let (mut a, mut b) = (j, (j + 1) % 3);
                if c[a] > c[b] {
                    std::mem::swap(&mut a, &mut b);
                }
                let (u, v) = (q[a], q[b]);
                let (dx, dy) = (v[0] - u[0], v[1] - u[1]);
                let l2 = dx * dx + dy * dy;
                if cross([u[0], u[1]], [v[0], v[1]], r).abs() < SAME * l2.sqrt() {
                    let k = (((r[0] - u[0]) * dx + (r[1] - u[1]) * dy) / l2).clamp(0.0, 1.0);
                    return ([u[0] + dx * k, u[1] + dy * k], u[2] + (v[2] - u[2]) * k);
                }
            }
            (r, plane(q, r))
        };
        let mut own: Vec<u32> = c.to_vec();
        let mut index = |out: &mut Surface, r: P2| {
            let (r, z) = seat(r);
            let v = vertex(out, *c, r, &|| z);
            own.iter().position(|o| *o == v).unwrap_or_else(|| {
                own.push(v);
                own.len() - 1
            })
        };
        let lines: Vec<[usize; 2]> = cuts.iter().map(|e| [index(&mut out, e[0]), index(&mut out, e[1])]).filter(|e| e[0] != e[1]).collect();
        // yerel koordinat: büyük sayıda basamak yitmesin
        let (x, y): (Vec<f64>, Vec<f64>) = own.iter().map(|v| (out.x[*v as usize] - p[0][0], out.y[*v as usize] - p[0][1])).unzip();
        let mut d = Delaunay::new(&x, &y);
        d.constrain(&lines);
        for k in d.tri.chunks_exact(3) {
            let k = [k[0], k[1], k[2]].map(|v| own[v]);
            let r = k.map(|v| xy(&out, v));
            // kenardaki noktaların yuvarlamadan doğan sıfır alanlı üçgeni
            let longest = (0..3).map(|j| hypot(r[j][0] - r[(j + 1) % 3][0], r[j][1] - r[(j + 1) % 3][1])).fold(0.0, f64::max);
            if cross(r[0], r[1], r[2]).abs() > SAME * longest {
                tri.push(k);
                layers.push(s.tri_layer[t]);
            }
        }
    }
    Surface::new(out.x, out.y, out.z, tri, layers, s.layers.clone())
}

/// Yüzeyin dış ve iç sınırları, halka halka.
pub fn outlines(s: &Surface) -> Vec<Vec<P2>> {
    let mut next: HashMap<u32, Vec<u32>> = HashMap::new();
    let edges = rim(s);
    edges.iter().for_each(|e| next.entry(e[0]).or_default().push(e[1]));
    let mut out = vec![];
    for e in &edges {
        let mut ring = vec![];
        let mut at = e[0];
        while let Some(n) = next.get_mut(&at).and_then(Vec::pop) {
            ring.push(xy(s, at));
            at = n;
        }
        if ring.len() > 2 {
            out.push(ring);
        }
    }
    out
}

/// `top`'u `base`'in üstüne koyar: örtüşen yerde `top` geçerlidir.
pub fn paste(base: &Surface, top: &Surface) -> Surface {
    // `top`'un kapladığı yer: dış halkaların içi, deliklerin dışı
    let rings = outlines(top);
    let mut rest = base.clone();
    for r in &rings {
        rest = split(&rest, r);
    }
    let mut boxes: Vec<[f64; 4]> = vec![];
    for t in &top.tri {
        let p = t.map(|v| xy(top, v));
        let f = |k: usize, o: fn(f64, f64) -> f64| o(o(p[0][k], p[1][k]), p[2][k]);
        boxes.push([f(0, f64::min), f(1, f64::min), f(0, f64::max), f(1, f64::max)]);
    }
    let covers = |p: P2| rings.iter().filter(|r| in_ring(r, p)).count() % 2 == 1;
    let rest = rest.keep(|t| !covers(mid(rest.tri[t].map(|v| xy(&rest, v)))));
    crate::surface::merge(&[rest, top.clone()])
}

/// İki komşu üçgenin karşı köşeleriyle Delaunay koşulu: `d`, `abc` çemberinin içinde mi.
fn in_circle(a: P2, b: P2, c: P2, d: P2) -> bool {
    let [p, q, r] = [a, b, c].map(|v| [v[0] - d[0], v[1] - d[1]]);
    let l = |v: P2| v[0] * v[0] + v[1] * v[1];
    let det = p[0] * (q[1] * l(r) - r[1] * l(q)) - p[1] * (q[0] * l(r) - r[0] * l(q)) + l(p) * (q[0] * r[1] - r[0] * q[1]);
    det > 1e-9 * (l(p) + l(q) + l(r))
}

/// Yüzeye nokta ekler: içinde olduğu üçgen (kenardaysa iki komşusu) bölünür. `settle` ise çevre üçgenler, kırıklık hattı dışında,
/// Delaunay koşuluna getirilir. Yüzeyin dışında ya da var olan köşede `None`.
pub fn insert(s: &Surface, p: P3, fixed: &Fixed, settle: bool) -> Option<Surface> {
    let q = [p[0], p[1]];
    if !p.iter().all(|v| v.is_finite()) || nearest_vertex(s, p[0], p[1], 1e-3).is_some() {
        return None;
    }
    let t = triangle_at(s, p[0], p[1])?;
    let mut out = s.clone();
    let v = push(&mut out, p);
    let near = |a: u32, b: u32| {
        let (a, b) = (xy(s, a), xy(s, b));
        cross(a, b, q).abs() < 1e-4 * hypot(b[0] - a[0], b[1] - a[1])
    };
    let c = s.tri[t];
    let on = (0..3).find(|j| near(c[*j], c[(j + 1) % 3]));
    let mut todo: Vec<[u32; 2]> = vec![];
    let mut divide = |out: &mut Surface, t: usize, skip: Option<usize>| {
        let c = out.tri[t];
        let mut first = true;
        for j in (0..3).filter(|j| Some(*j) != skip) {
            let new = [c[j], c[(j + 1) % 3], v];
            todo.push([new[0], new[1]]);
            if std::mem::take(&mut first) {
                out.tri[t] = new;
            } else {
                out.tri.push(new);
                out.tri_layer.push(out.tri_layer[t]);
            }
        }
    };
    divide(&mut out, t, on);
    if let Some(j) = on {
        let (a, b) = (c[j], c[(j + 1) % 3]);
        if let Some(u) = (0..s.tri.len()).find(|u| *u != t && s.tri[*u].contains(&a) && s.tri[*u].contains(&b)) {
            let k = (0..3).find(|k| [s.tri[u][*k], s.tri[u][(k + 1) % 3]].iter().all(|w| *w == a || *w == b));
            divide(&mut out, u, k);
        }
    }
    let mut left = if settle { 10_000 } else { 0 };
    while let Some([a, b]) = todo.pop().filter(|_| left > 0) {
        left -= 1;
        if fixed.edge(&out, a, b) {
            continue;
        }
        let find = |has: bool| {
            (0..out.tri.len()).find(|t| out.tri[*t].contains(&a) && out.tri[*t].contains(&b) && out.tri[*t].contains(&v) == has)
        };
        let (Some(t), Some(u)) = (find(true), find(false)) else { continue };
        let Some(d) = out.tri[u].iter().copied().find(|w| *w != a && *w != b) else { continue };
        let [pa, pb, pd] = [a, b, d].map(|w| xy(&out, w));
        let ordered = cross(pa, pb, q) > 0.0;
        let (x, y) = if ordered { (a, b) } else { (b, a) };
        let inside = if ordered { in_circle(pa, pb, q, pd) } else { in_circle(pb, pa, q, pd) };
        // dörtgen dışbükey olmalı
        if inside && cross(q, pd, pa) * cross(q, pd, pb) < 0.0 {
            out.tri[t] = [x, d, v];
            out.tri[u] = [d, y, v];
            todo.extend([[x, d], [d, y]]);
        }
    }
    Some(Surface::new(out.x, out.y, out.z, out.tri, out.tri_layer, out.layers))
}

/// Köşeyi taşır. Çevresindeki üçgenler ters dönmüyorsa bağları kalır; dönerse nokta çıkarılıp yeni yerine eklenir.
pub fn relocate(s: &Surface, v: usize, to: P3, fixed: &Fixed) -> Option<Surface> {
    if !to.iter().all(|c| c.is_finite()) {
        return None;
    }
    let mut out = s.clone();
    (out.x[v], out.y[v], out.z[v]) = (to[0], to[1], to[2]);
    let turned = (0..s.tri.len()).filter(|t| s.tri[*t].contains(&(v as u32))).any(|t| out.area2(t) <= 1e-6);
    if !turned {
        return Some(out);
    }
    insert(&remove_vertex(s, v), to, fixed, true)
}

/// Üç köşeye üçgen ekler; var olan üçgenle örtüşürse ya da köşe yoksa `None`.
pub fn fill(s: &Surface, at: [P2; 3], near: f64) -> Option<Surface> {
    let v = at.map(|p| nearest_vertex(s, p[0], p[1], near).map(|v| v as u32));
    let v = [v[0]?, v[1]?, v[2]?];
    let mut p = v.map(|v| xy(s, v));
    let mut v = v;
    if cross(p[0], p[1], p[2]) < 0.0 {
        v.swap(1, 2);
        p.swap(1, 2);
    }
    let area = cross(p[0], p[1], p[2]) / 2.0;
    if area < 1e-6 || smallest(p) < 1e-3 {
        return None;
    }
    // öteki üçgenlerle ortak alanı olmamalı
    let over = s.tri.iter().any(|t| {
        let q = t.map(|w| xy(s, w));
        overlap(p, q) > 1e-6 * area.max(1.0)
    });
    if over {
        return None;
    }
    let mut out = s.clone();
    out.tri.push(v);
    out.tri_layer.push(out.tri_layer.last().copied().unwrap_or(0));
    Some(out)
}
/// Saat yönünün tersine iki üçgenin ortak alanı.
fn overlap(p: [P2; 3], q: [P2; 3]) -> f64 {
    if (0..2).any(|k| {
        let r = |t: &[P2; 3]| (t[0][k].min(t[1][k]).min(t[2][k]), t[0][k].max(t[1][k]).max(t[2][k]));
        let (a, b) = (r(&p), r(&q));
        a.1 <= b.0 || b.1 <= a.0
    }) {
        return 0.0;
    }
    let mut poly = p.to_vec();
    for j in 0..3 {
        let (a, b) = (q[j], q[(j + 1) % 3]);
        let mut next = vec![];
        for i in 0..poly.len() {
            let (u, v) = (poly[i], poly[(i + 1) % poly.len()]);
            let (du, dv) = (cross(a, b, u), cross(a, b, v));
            if du >= 0.0 {
                next.push(u);
            }
            if (du > 0.0) != (dv > 0.0) && du != dv {
                let t = du / (du - dv);
                next.push([u[0] + (v[0] - u[0]) * t, u[1] + (v[1] - u[1]) * t]);
            }
        }
        poly = next;
        if poly.len() < 3 {
            return 0.0;
        }
    }
    let o = poly[0];
    (1..poly.len() - 1).map(|i| cross(o, poly[i], poly[i + 1])).sum::<f64>() / 2.0
}

/// Kotları `dz` kadar değiştirir; `ring` verilirse yalnız içindeki köşelerin.
pub fn raise(s: &Surface, dz: f64, ring: &[P2]) -> Surface {
    let mut out = s.clone();
    for v in 0..s.x.len() {
        if ring.len() < 3 || in_ring(ring, [s.x[v], s.y[v]]) {
            out.z[v] += dz;
        }
    }
    out
}

/// Sadeleştirir: sonuç, asıl yüzeyden düşeyde en çok `most` ayrılır; dış sınır ve kırıklık hatları kalır. Dönen ikinci değer, iki
/// yüzeyin kesin kesişiminden bulunan gerçek en büyük sapmadır.
pub fn simplify(s: &Surface, most: f64, fixed: &Fixed) -> Option<(Surface, f64)> {
    let full = Tin::new(s.to_tin()?);
    let edges = rim(s);
    let mut keep: Vec<u32> = edges.iter().flatten().copied().collect();
    let mut must: HashSet<[u32; 2]> = edges.iter().map(|e| [e[0].min(e[1]), e[0].max(e[1])]).collect();
    for t in &s.tri {
        for j in 0..3 {
            let (a, b) = (t[j], t[(j + 1) % 3]);
            if fixed.edge(s, a, b) {
                keep.extend([a, b]);
                must.insert([a.min(b), a.max(b)]);
            }
        }
    }
    keep.sort_unstable();
    keep.dedup();
    let mut must: Vec<[u32; 2]> = must.into_iter().collect();
    must.sort_unstable();
    let rings = outlines(s);
    let build = |keep: &[u32]| {
        let o = xy(s, keep[0]);
        let (x, y): (Vec<f64>, Vec<f64>) = keep.iter().map(|v| (xy(s, *v)[0] - o[0], xy(s, *v)[1] - o[1])).unzip();
        let place: HashMap<u32, usize> = keep.iter().enumerate().map(|(i, v)| (*v, i)).collect();
        let mut d = Delaunay::new(&x, &y);
        d.constrain(&must.iter().map(|e| [place[&e[0]], place[&e[1]]]).collect::<Vec<_>>());
        let tri: Vec<[u32; 3]> = d.tri.chunks_exact(3).map(|t| [t[0], t[1], t[2]].map(|v| keep[v])).collect();
        let n = tri.len();
        let all = Surface::new(s.x.clone(), s.y.clone(), s.z.clone(), tri, vec![0; n], s.layers.clone());
        all.keep(|t| {
            let p = mid(all.tri[t].map(|v| xy(&all, v)));
            all.area2(t) > 1e-9 && rings.iter().filter(|r| in_ring(r, p)).count() % 2 == 1
        })
    };
    let mut have: HashSet<u32> = keep.iter().copied().collect();
    loop {
        let now = build(&keep);
        let t = Tin::new(now.to_tin()?);
        // her yeni üçgende en çok ayrılan köşe eklenir: komşu üçgenlerde fazladan nokta birikmez
        let mut worst: HashMap<usize, (f64, u32)> = HashMap::new();
        for v in (0..s.x.len() as u32).filter(|v| !have.contains(v)) {
            let p = xy(s, v);
            let Some(k) = t.triangle_at(p[0], p[1]) else { continue };
            let d = (t.z_at(p[0], p[1]) - s.z[v as usize]).abs();
            if d > most && worst.get(&k).is_none_or(|w| d > w.0) {
                worst.insert(k, (d, v));
            }
        }
        if worst.is_empty() {
            // köşelerde sağlanan sınır, kenarların kesiştiği yerde aşılabilir
            let mut far = 0.0f64;
            let mut add: HashSet<u32> = HashSet::new();
            prism::pieces(&full, prism::Design::Surface(&t), None, |k, p| {
                let d = p.iter().map(|q| q[2].abs()).fold(0.0, f64::max);
                far = far.max(d);
                if d > most {
                    let c = full.m.corners(k).map(|v| full.m.world(v));
                    let new = c.iter().filter_map(|w| nearest_vertex(s, w[0], w[1], 2e-3)).map(|v| v as u32).filter(|v| !have.contains(v));
                    add.extend(new);
                }
            });
            if add.is_empty() {
                return Some((now, far));
            }
            worst = add.into_iter().enumerate().map(|(k, v)| (k, (0.0, v))).collect();
        }
        let mut new: Vec<u32> = worst.into_values().map(|w| w.1).collect();
        new.sort_unstable();
        have.extend(&new);
        keep.extend(new);
    }
}

/// Eğrileri yumuşatır (`passes` kez köşe kesme). Yumuşatılan her parça, kendi seviyesinin yarım aralık yakınındaki kotlarda kalır;
/// kalmıyorsa o yer asıl haline yaklaştırılır. Kot bantları ayrık olduğundan farklı seviyeli eğriler kesişmez.
pub fn smooth(t: &Tin, lines: &[Contour], interval: f64, passes: u32) -> Vec<Contour> {
    let band = 0.45 * interval;
    let safe = |level: f64, a: P2, b: P2| {
        let n = ((hypot(b[0] - a[0], b[1] - a[1]) / 0.5).ceil() as usize).clamp(1, 64);
        (0..=n).all(|i| {
            let k = i as f64 / n as f64;
            (t.z_at(a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k) - level).abs() <= band
        })
    };
    lines
        .iter()
        .map(|c| {
            let closed = c.points.len() > 3 && c.points[0] == c.points[c.points.len() - 1];
            let mut p = c.points.clone();
            for _ in 0..passes {
                let n = p.len();
                if n < 3 {
                    break;
                }
                let mut out = if closed { vec![] } else { vec![p[0]] };
                let corners = if closed { 0..n - 1 } else { 1..n - 1 };
                for i in corners {
                    let (a, q, b) = (p[if i == 0 { n - 2 } else { i - 1 }], p[i], p[i + 1]);
                    let toward = |r: P2, k: f64| [q[0] + (r[0] - q[0]) * k, q[1] + (r[1] - q[1]) * k];
                    // köşe kesiği, bandın dışına çıkıyorsa küçülür
                    let cut = [0.25, 0.125, 0.0625].into_iter().map(|k| (toward(a, k), toward(b, k))).find(|(u, v)| safe(c.level, *u, *v));
                    match cut {
                        Some((u, v)) => out.extend([u, v]),
                        None => out.push(q),
                    }
                }
                if closed {
                    out.push(out[0]);
                } else {
                    out.push(p[n - 1]);
                }
                p = out;
            }
            Contour { points: p, ..c.clone() }
        })
        .collect()
}

/// Verilen yerden en dik iniş: su yolunun noktaları. Çukurda ya da yüzeyin kenarında biter; yer yüzeyin dışındaysa boş.
pub fn descend(t: &Tin, x: f64, y: f64) -> Vec<P3> {
    let z = t.z_at(x, y);
    let Some(mut k) = t.triangle_at(x, y).filter(|_| !z.is_nan()) else { return vec![] };
    let m = &t.m;
    let mut sides: HashMap<[u32; 2], Vec<usize>> = HashMap::with_capacity(m.triangle_count() * 2);
    let mut star: HashMap<u32, Vec<usize>> = HashMap::new();
    for t in 0..m.triangle_count() {
        let c = m.corners(t).map(|v| v as u32);
        for j in 0..3 {
            let (a, b) = (c[j], c[(j + 1) % 3]);
            sides.entry([a.min(b), a.max(b)]).or_default().push(t);
            star.entry(a).or_default().push(t);
        }
    }
    let world = |v: u32| m.world(v as usize);
    let mut p = [x, y, z];
    let mut out = vec![p];
    // `Some(v)`: köşede duruluyor
    let mut corner: Option<u32> = None;
    for _ in 0..4 * m.triangle_count() + 16 {
        if let Some(v) = corner {
            // köşeden: içine inilebilen üçgenlerin ve inen kenarların en diki
            let mut best: Option<(f64, Result<usize, u32>)> = None;
            for &t in &star[&v] {
                let c = m.corners(t).map(|v| v as u32);
                let j = c.iter().position(|w| *w == v).unwrap_or(0);
                let (a, b) = (c[(j + 1) % 3], c[(j + 2) % 3]);
                for w in [a, b] {
                    let q = world(w);
                    let s = (p[2] - q[2]) / hypot(q[0] - p[0], q[1] - p[1]);
                    if s > 1e-9 && best.is_none_or(|b| s > b.0) {
                        best = Some((s, Err(w)));
                    }
                }
                let Some(g) = m.gradient(t) else { continue };
                let (d, s) = ([-g[0], -g[1]], hypot(g[0], g[1]));
                let (qa, qb) = (world(a), world(b));
                let turn = |q: P3| (q[0] - p[0]) * d[1] - (q[1] - p[1]) * d[0];
                let ccw = (qa[0] - p[0]) * (qb[1] - p[1]) - (qa[1] - p[1]) * (qb[0] - p[0]);
                if s > 1e-9 && turn(qa) * ccw > 0.0 && turn(qb) * ccw < 0.0 && best.is_none_or(|b| s > b.0) {
                    best = Some((s, Ok(t)));
                }
            }
            match best {
                Some((_, Err(w))) => {
                    p = world(w);
                    corner = Some(w);
                    out.push(p);
                    continue;
                }
                Some((_, Ok(t))) => k = t,
                None => break,
            }
        }
        // üçgenin içinde en dik iniş doğrultusunda kenara kadar
        let c = m.corners(k).map(|v| v as u32);
        let g = m.gradient(k).unwrap_or([0.0; 2]);
        let d = [-g[0], -g[1]];
        if hypot(d[0], d[1]) < 1e-9 {
            break;
        }
        let mut exit: Option<(f64, usize, f64)> = None;
        for j in 0..3 {
            let (a, b) = (world(c[j]), world(c[(j + 1) % 3]));
            let e = [b[0] - a[0], b[1] - a[1]];
            let det = d[0] * e[1] - d[1] * e[0];
            if det.abs() < 1e-14 {
                continue;
            }
            let w = [a[0] - p[0], a[1] - p[1]];
            let (r, u) = ((w[0] * e[1] - w[1] * e[0]) / det, (w[0] * d[1] - w[1] * d[0]) / det);
            let far = r * hypot(d[0], d[1]);
            if far > 1e-7 && (-1e-9..=1.0 + 1e-9).contains(&u) && exit.is_none_or(|x| r < x.0) {
                exit = Some((r, j, u.clamp(0.0, 1.0)));
            }
        }
        let Some((_, j, u)) = exit else { break };
        let (va, vb) = (c[j], c[(j + 1) % 3]);
        let (a, b) = (world(va), world(vb));
        p = [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * u);
        out.push(p);
        let l = hypot(b[0] - a[0], b[1] - a[1]);
        if u * l < 1e-6 || (1.0 - u) * l < 1e-6 {
            corner = Some(if u < 0.5 { va } else { vb });
            p = world(corner.unwrap_or(va));
            continue;
        }
        corner = None;
        let Some(&next) = sides[&[va.min(vb), va.max(vb)]].iter().find(|t| **t != k) else { break };
        // komşu üçgen de bu kenara iniyorsa su kenar boyunca aşağı akar
        let g = m.gradient(next).unwrap_or([0.0; 2]);
        let o = m.corners(next).map(|v| v as u32).into_iter().find(|v| *v != va && *v != vb).map_or(p, world);
        let side = |q: P2| (b[0] - a[0]) * q[1] - (b[1] - a[1]) * q[0];
        if side([-g[0], -g[1]]) * side([o[0] - a[0], o[1] - a[1]]) > 0.0 {
            k = next;
        } else if (a[2] - b[2]).abs() < 1e-9 {
            break;
        } else {
            let low = if a[2] < b[2] { va } else { vb };
            p = world(low);
            corner = Some(low);
            out.push(p);
        }
    }
    out
}
