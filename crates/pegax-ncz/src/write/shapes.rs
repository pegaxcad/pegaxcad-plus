//! Yazıcının geometrisi: sınır kutuları, yay açılımı, delikli dolgunun tek çevreye indirgenmesi.

use pegax_geom::arc::bulge_arc;
use pegax_geom::clip::in_poly;
use pegax_geom::math::{cos, sin, to_radians};
use pegax_geom::predicates::orient2d;
use std::f64::consts::PI;

/// en küçük x, y, en büyük x, y
pub type Rect = [f64; 4];
pub const EMPTY: Rect = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];

pub fn grow(r: &mut Rect, p: [f64; 2]) {
    *r = [r[0].min(p[0]), r[1].min(p[1]), r[2].max(p[0]), r[3].max(p[1])];
}

pub fn extent(p: impl Iterator<Item = [f64; 2]>) -> Rect {
    p.fold(EMPTY, |mut r, p| {
        grow(&mut r, p);
        r
    })
}

/// Tam turu [0, tur) aralığına indirger.
pub fn turn(a: f64, full: f64) -> f64 {
    let r = a.rem_euclid(full);
    if r >= full {
        0.0
    } else {
        r
    }
}

/// Derece → [0, 2π) radyan; tam çemberse `None`.
pub fn arc_angles(start: f64, end: f64) -> Option<[f64; 2]> {
    let (a, b) = (turn(start, 360.0), turn(end, 360.0));
    ((a - b).abs() > 1e-9).then(|| [to_radians(a), to_radians(b)])
}

pub fn arc_extent(c: [f64; 3], r: f64, a: f64, b: f64) -> Rect {
    let b = if b < a { b + 2.0 * PI } else { b };
    let at = |t: f64| [c[0] + r * cos(t), c[1] + r * sin(t)];
    // eksen uçları tam değerle
    let axes = (1..8).filter(|k| (a..b).contains(&(*k as f64 * PI / 2.0))).map(|k| match k % 4 {
        0 => [c[0] + r, c[1]],
        1 => [c[0], c[1] + r],
        2 => [c[0] - r, c[1]],
        _ => [c[0], c[1] - r],
    });
    extent([at(a), at(b)].into_iter().chain(axes))
}

/// Yerleşimin sınır kutusu; boş blokta yerleşim noktası.
pub fn placed(r: Rect, p: [f64; 3], sx: f64, sy: f64, rot: f64) -> Rect {
    if r[0] > r[2] {
        return [p[0], p[1], p[0], p[1]];
    }
    let (c, s) = (cos(rot), sin(rot));
    extent([[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]].iter().map(|q| {
        let (x, y) = (q[0] * sx, q[1] * sy);
        [p[0] + c * x - s * y, p[1] + s * x + c * y]
    }))
}

/// Köşeler; NCZ'de yay köşesi olmadığından yaylı parçalar ara noktalarla açılır, kot doğrusal ilerler.
pub fn flatten(p: &[f64], bulge: &[f64], closed: bool) -> Vec<[f64; 3]> {
    let v: Vec<[f64; 3]> = p.chunks_exact(3).map(|q| [q[0], q[1], q[2]]).collect();
    if bulge.is_empty() {
        return v;
    }
    let mut out = vec![];
    let mut mid = vec![];
    for (k, a) in v.iter().enumerate() {
        out.push(*a);
        let b = v[(k + 1) % v.len()];
        let bend = bulge.get(k).copied().unwrap_or(0.0);
        if (k + 1 == v.len() && !closed) || !bend.is_finite() || bend.abs() < 1e-9 || a[..2] == b[..2] {
            continue;
        }
        mid.clear();
        bulge_arc(a[0], a[1], b[0], b[1], bend, &mut mid);
        let n = mid.len() / 2 + 1;
        out.extend(mid.chunks_exact(2).enumerate().map(|(i, q)| [q[0], q[1], a[2] + (b[2] - a[2]) * (i + 1) as f64 / n as f64]));
    }
    out
}

/// Çift-tek kuralına göre dolu bölgeler. NCZ'nin dolgulu alanı tek çevre tuttuğundan delikler, dış çevreye üst üste
/// binen iki kenarla (köprü) bağlanır: alan aynı kalır.
pub fn regions(loops: &[Vec<f64>]) -> Vec<Vec<[f64; 2]>> {
    let rings: Vec<Vec<[f64; 2]>> = loops
        .iter()
        .map(|l| {
            let mut v: Vec<[f64; 2]> = l.chunks_exact(2).map(|q| [q[0], q[1]]).filter(|q| q.iter().all(|v| v.is_finite())).collect();
            v.dedup();
            while v.len() > 1 && v.first() == v.last() {
                v.pop();
            }
            v
        })
        .filter(|v| v.len() >= 3)
        .collect();
    if rings.len() == 1 {
        return rings;
    }
    // hepsi saat yönünün tersine; delikler köprülenirken ters çevrilir
    let area = |v: &[[f64; 2]]| (0..v.len()).map(|k| orient2d(v[0], v[k], v[(k + 1) % v.len()])).sum::<f64>();
    let rings: Vec<Vec<[f64; 2]>> = rings.into_iter().map(|v| if area(&v) < 0.0 { v.into_iter().rev().collect() } else { v }).collect();
    let flat: Vec<Vec<f64>> = rings.iter().map(|r| r.iter().flatten().copied().collect()).collect();
    let boxes: Vec<Rect> = rings.iter().map(|r| extent(r.iter().copied())).collect();
    let inside = |k: usize, j: usize| {
        let (a, b, p) = (boxes[k], boxes[j], rings[k][0]);
        j != k && a[0] >= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] <= b[3] && in_poly(&flat[j], p[0], p[1])
    };
    let parents: Vec<Vec<usize>> = (0..rings.len()).map(|k| (0..rings.len()).filter(|j| inside(k, *j)).collect()).collect();
    let mut out = vec![];
    for k in (0..rings.len()).filter(|k| parents[*k].len() % 2 == 0) {
        let mut holes: Vec<&[[f64; 2]]> = (0..rings.len())
            .filter(|h| parents[*h].len() == parents[k].len() + 1 && parents[*h].contains(&k))
            .map(|h| &rings[h][..])
            .collect();
        let right = |h: &[[f64; 2]]| h.iter().map(|q| q[0]).fold(f64::NEG_INFINITY, f64::max);
        // en sağdaki delik önce: sağındaki her şey çevreye katılmış olur, görülen bir köşe hep bulunur
        holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
        let mut ring = rings[k].clone();
        for i in 0..holes.len() {
            ring = bridge(ring, holes[i], &holes[i..]);
        }
        out.push(ring);
    }
    out
}

fn bridge(ring: Vec<[f64; 2]>, hole: &[[f64; 2]], others: &[&[[f64; 2]]]) -> Vec<[f64; 2]> {
    let h = (0..hole.len()).max_by(|a, b| hole[*a][0].total_cmp(&hole[*b][0])).unwrap_or(0);
    let p = hole[h];
    let dist = |q: &[f64; 2]| (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2);
    let mut order: Vec<usize> = (0..ring.len()).collect();
    order.sort_by(|a, b| dist(&ring[*a]).total_cmp(&dist(&ring[*b])));
    let crosses = |q: [f64; 2], poly: &[[f64; 2]]| {
        (0..poly.len()).any(|k| {
            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
            orient2d(p, q, a) * orient2d(p, q, b) < 0.0 && orient2d(a, b, p) * orient2d(a, b, q) < 0.0
        })
    };
    // çok köşeli çevrede arama sınırlı: bulunamazsa en yakın köşe
    let free = |k: &&usize| !crosses(ring[**k], &ring) && !others.iter().any(|o| crosses(ring[**k], o));
    let at = *order.iter().take(500).find(free).unwrap_or(&order[0]);
    let mut out = ring[..=at].to_vec();
    out.extend(hole[..=h].iter().rev().chain(hole[h..].iter().rev()));
    out.extend(&ring[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(r: &[[f64; 2]]) -> f64 {
        (0..r.len()).map(|k| r[k][0] * r[(k + 1) % r.len()][1] - r[(k + 1) % r.len()][0] * r[k][1]).sum::<f64>().abs() / 2.0
    }
    fn square(x: f64, y: f64, s: f64, ccw: bool) -> Vec<f64> {
        let v = [x, y, x + s, y, x + s, y + s, x, y + s, x, y];
        if ccw {
            v.to_vec()
        } else {
            v.chunks(2).rev().flatten().copied().collect()
        }
    }

    #[test]
    fn holes_are_bridged_without_changing_the_area() {
        // 100×100 içinde üç delik; birinin içinde ada; dışarıda ayrı kare. Yönler karışık
        let loops = [
            square(0.0, 0.0, 100.0, true),
            square(10.0, 10.0, 20.0, true),
            square(40.0, 40.0, 50.0, false),
            square(10.0, 60.0, 15.0, false),
            square(50.0, 50.0, 10.0, true),
            square(200.0, 0.0, 7.0, true),
        ];
        let r = regions(&loops);
        let areas: Vec<f64> = r.iter().map(|r| area(r)).collect();
        assert_eq!(areas, [10_000.0 - 400.0 - 2500.0 - 225.0, 100.0, 49.0]);
        // köprüler hiçbir kenarı kesmez
        let ring = &r[0];
        let n = ring.len();
        for i in 0..n {
            for j in 0..n {
                let (a, b, c, d) = (ring[i], ring[(i + 1) % n], ring[j], ring[(j + 1) % n]);
                assert!(orient2d(a, b, c) * orient2d(a, b, d) >= 0.0 || orient2d(c, d, a) * orient2d(c, d, b) >= 0.0);
            }
        }
    }

    #[test]
    fn arcs() {
        assert_eq!(arc_angles(0.0, 360.0), None);
        assert_eq!(arc_angles(-90.0, 450.0), Some([1.5 * PI, 0.5 * PI]));
        // 270° → 90°: sağ yarım çember
        let r = arc_extent([10.0, 20.0, 0.0], 2.0, 1.5 * PI, 0.5 * PI);
        assert!(r.iter().zip([10.0, 18.0, 12.0, 22.0]).all(|(a, b)| (a - b).abs() < 1e-12), "{r:?}");
        let r = arc_extent([0.0; 3], 1.0, 0.1, 0.2);
        assert!((r[0] - 0.2f64.cos()).abs() < 1e-15 && (r[3] - 0.2f64.sin()).abs() < 1e-15);
    }

    #[test]
    fn bulges_become_vertices() {
        // kapalı, ikinci kenarı yarım çember
        let v = flatten(&[0.0, 0.0, 1.0, 2.0, 0.0, 3.0], &[0.0, 1.0], true);
        assert_eq!(v.len(), 2 + 35);
        assert!(v[2..].iter().all(|q| ((q[0] - 1.0).hypot(q[1]) - 1.0).abs() < 1e-14 && q[2] < 3.0 && q[2] > 1.0));
        assert_eq!(flatten(&[0.0, 0.0, 0.0, 2.0, 0.0, 0.0], &[0.0, 1.0], false).len(), 2);
    }

    #[test]
    fn placements() {
        let r = placed([0.0, 0.0, 2.0, 1.0], [10.0, 10.0, 0.0], 2.0, -1.0, PI / 2.0);
        assert!(r.iter().zip([10.0, 10.0, 11.0, 14.0]).all(|(a, b)| (a - b).abs() < 1e-12), "{r:?}");
        assert_eq!(placed(EMPTY, [1.0, 2.0, 3.0], 1.0, 1.0, 0.0), [1.0, 2.0, 1.0, 2.0]);
    }
}
