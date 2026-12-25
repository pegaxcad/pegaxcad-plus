//! Revizyon bulutu: taban halkasının kenarları dışa bakan yaylara bölünür. Halka nesnede saklanır (`outline`: yay boyu, 0,
//! köşeler); tutamaklar halkanındır, yaylar ondan üretilir.

use crate::prims::{dist, lerp, P2};
use pegax_geom::math::{atan2, hypot};
use pegax_model::{Entity, Kind};

/// Yayların kabarıklığı.
const BULGE: f64 = 0.5;
/// Bundan keskin dönüş köşedir, radyan.
const CORNER: f64 = 0.35;

/// Nesne bulutsa yay boyu ve halkası.
pub fn ring_of(e: &Entity) -> Option<(f64, Vec<P2>)> {
    let o = e.outline.as_ref().filter(|o| e.kind == Kind::LwPolyline && o.len() >= 8)?;
    Some((o[0], o[2..].as_chunks::<2>().0.to_vec()))
}

/// `like`'ın görünümünde bulut; halka üç köşeden azsa ya da yay boyu geçersizse yok.
pub fn cloud(ring: &[P2], size: f64, like: &Entity) -> Option<Entity> {
    let mut v: Vec<P2> = vec![];
    ring.iter().filter(|p| p[0].is_finite() && p[1].is_finite()).for_each(|p| {
        if v.last().is_none_or(|q| dist(*q, *p) > 1e-9) {
            v.push(*p);
        }
    });
    if v.len() > 1 && dist(v[0], v[v.len() - 1]) <= 1e-9 {
        v.pop();
    }
    let n = v.len();
    if n < 3 || size.is_nan() || size <= 0.0 {
        return None;
    }
    let o = v[0];
    let area: f64 =
        (0..n).map(|i| (v[i], v[(i + 1) % n])).map(|(p, q)| (p[0] - o[0]) * (q[1] - o[1]) - (q[0] - o[0]) * (p[1] - o[1])).sum();
    let bend = |k: usize| {
        let (a, b, c) = (v[(k + n - 1) % n], v[k], v[(k + 1) % n]);
        let (u, w) = ([b[0] - a[0], b[1] - a[1]], [c[0] - b[0], c[1] - b[1]]);
        atan2(u[0] * w[1] - u[1] * w[0], u[0] * w[0] + u[1] * w[1]).abs()
    };
    let mut corners: Vec<usize> = (0..n).filter(|k| bend(*k) > CORNER).collect();
    let smooth = corners.is_empty();
    if smooth {
        corners.push(0);
    }
    let mut p: Vec<P2> = vec![];
    for (i, from) in corners.iter().enumerate() {
        // köşeden köşeye, yol boyunca eşit aralık
        let to = corners.get(i + 1).copied().unwrap_or(corners[0] + n);
        let run: Vec<P2> = (*from..=to).map(|k| v[k % n]).collect();
        let total: f64 = run.windows(2).map(|w| dist(w[0], w[1])).sum();
        let parts = ((total / size).round() as usize).clamp(if smooth { 3 } else { 1 }, 20_000);
        let (mut k, mut done) = (0, 0.0);
        for j in 0..parts {
            let s = total * j as f64 / parts as f64;
            while k + 2 < run.len() && done + dist(run[k], run[k + 1]) < s {
                done += dist(run[k], run[k + 1]);
                k += 1;
            }
            p.push(lerp(run[k], run[k + 1], ((s - done) / hypot(run[k + 1][0] - run[k][0], run[k + 1][1] - run[k][1])).clamp(0.0, 1.0)));
        }
    }
    let side = if area > 0.0 { BULGE } else { -BULGE };
    let z = like.z.unwrap_or(if like.kind == Kind::LwPolyline { like.f.first().copied().unwrap_or(0.0) } else { 0.0 });
    let mut f = vec![z];
    p.iter().for_each(|q| f.extend([q[0], q[1], side]));
    let mut e = like.like(Kind::LwPolyline, f, vec![1]);
    e.width = like.width;
    let mut o = vec![size, 0.0];
    o.extend(v.as_flattened());
    e.outline = Some(o);
    Some(e)
}
