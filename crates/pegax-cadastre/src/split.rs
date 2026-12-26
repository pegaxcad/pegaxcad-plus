//! İfraz: parseli verilen alan, cephe ya da sayıya göre böler.

use crate::polygon::{area, inside, overlay, Op, Ring, Shape};
use crate::P2;
use pegax_geom::math::hypot;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Way {
    /// kesenler verilen doğruya koşut; ondan başlar
    #[default]
    Parallel,
    /// kesenler verilen doğruya dik (cephe bölme); ilk noktanın ucundan başlar
    Across,
    /// kesenler sınırdaki bir noktadan çıkar
    Point,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum By {
    /// eşit alanlı `n` parça
    #[default]
    Count,
    /// alanlar, m²; artan son parça olur
    Areas,
    /// doğru boyunca (dik kesende) ya da doğrudan (koşut kesende) genişlikler, m; artan son parça olur
    Widths,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// istenen toplam parselden büyük: parselin alanı ya da genişliği
    TooMuch(f64),
    /// noktadan çıkan kesen parselin dışına taşıyor
    Unseen,
    /// adalı parsel noktadan bölünemez
    Holes,
    Invalid,
}

/// Parsel, kesenlerin sırasıyla parçalara bölünür. Tek kesen birden çok ayrı parça ayırabilir (içbükey parsel).
pub fn split(s: &Shape, line: [P2; 2], way: Way, by: By, sizes: &[f64]) -> Result<Vec<Vec<Shape>>, Fault> {
    let total = s.area();
    let count = sizes.first().copied().unwrap_or(0.0);
    let sizes: Vec<f64> = match by {
        By::Count if (2.0..=1000.0).contains(&count) && count.fract() == 0.0 => vec![total / count; count as usize - 1],
        By::Count => return Err(Fault::Invalid),
        _ => sizes.to_vec(),
    };
    if sizes.is_empty() || sizes.iter().any(|v| !(*v > 0.0 && v.is_finite())) {
        return Err(Fault::Invalid);
    }
    if way == Way::Point {
        return if by == By::Widths { Err(Fault::Invalid) } else { fan(s, line[0], &sizes) };
    }
    let d = [line[1][0] - line[0][0], line[1][1] - line[0][1]];
    let l = hypot(d[0], d[1]);
    if l == 0.0 || !l.is_finite() {
        return Err(Fault::Invalid);
    }
    let mut n = [d[0] / l, d[1] / l];
    let c = s.centroid();
    if way == Way::Parallel {
        // başlangıç çizilen doğrunun olduğu yandır
        n = [-n[1], n[0]];
        if (c[0] - line[0][0]) * n[0] + (c[1] - line[0][1]) * n[1] < 0.0 {
            n = [-n[0], -n[1]];
        }
    }
    let o = s.0[0][0];
    let at = |p: P2| (p[0] - o[0]) * n[0] + (p[1] - o[1]) * n[1];
    let ends = s.0[0].iter().fold([f64::INFINITY, f64::NEG_INFINITY], |e, p| [e[0].min(at(*p)), e[1].max(at(*p))]);
    let mut cuts = vec![];
    let mut sum = 0.0;
    for v in &sizes {
        sum += v;
        let limit = if by == By::Widths { ends[1] - ends[0] } else { total };
        if sum > limit * (1.0 + 1e-9) {
            return Err(Fault::TooMuch(limit));
        }
        if sum >= limit * (1.0 - 1e-9) {
            break;
        }
        cuts.push(if by == By::Widths { ends[0] + sum } else { offset(s, at, ends, sum) });
    }
    // parçalar, uçları parselin dışına taşan şeritlerle ayrılır
    let b = s.bounds();
    let far = hypot(b[2] - b[0], b[3] - b[1]) * 2.0 + 1.0;
    let base = [o[0], o[1]];
    let place = |t: f64, side: f64| [base[0] + n[0] * t - n[1] * side, base[1] + n[1] * t + n[0] * side];
    let edges: Vec<f64> = [ends[0] - far].into_iter().chain(cuts).chain([ends[1] + far]).collect();
    let strip = |w: &[f64]| {
        let r = vec![place(w[0], far), place(w[0], -far), place(w[1], -far), place(w[1], far)];
        Shape::new(vec![r]).map_or(vec![], |r| overlay(std::slice::from_ref(s), &[r], Op::Both))
    };
    Ok(edges.windows(2).map(strip).filter(|p| !p.is_empty()).collect())
}

/// `at` ekseninde, gerisinde `want` alan bırakan yer.
fn offset(s: &Shape, at: impl Fn(P2) -> f64, ends: [f64; 2], want: f64) -> f64 {
    let behind = |t: f64| s.0.iter().map(|r| area(&clip(r, |p| t - at(p)))).sum::<f64>();
    let (mut a, mut b) = (ends[0], ends[1]);
    for _ in 0..200 {
        let m = (a + b) / 2.0;
        if m <= a || m >= b {
            break;
        }
        if behind(m) < want {
            a = m;
        } else {
            b = m;
        }
    }
    (a + b) / 2.0
}

/// Yarı düzlemde (f ≥ 0) kalan halka. İçbükeyde parçalar üst üste gelen kenarlarla bağlı kalır; alan doğrudur.
fn clip(r: &[P2], f: impl Fn(P2) -> f64) -> Ring {
    let mut out = vec![];
    for i in 0..r.len() {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        let (x, y) = (f(a), f(b));
        if x >= 0.0 {
            out.push(a);
        }
        if (x > 0.0 && y < 0.0) || (x < 0.0 && y > 0.0) {
            let t = x / (x - y);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

/// Sınırdaki `p`'ye en yakın noktadan çıkan kesenler; parçalar sınır boyunca saat yönünün tersine sıralanır.
fn fan(s: &Shape, p: P2, sizes: &[f64]) -> Result<Vec<Vec<Shape>>, Fault> {
    let [r] = &s.0[..] else { return Err(Fault::Holes) };
    let foot = |i: usize| {
        let (a, b) = (r[i], r[(i + 1) % r.len()]);
        let d = [b[0] - a[0], b[1] - a[1]];
        let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
        let q = [a[0] + d[0] * t, a[1] + d[1] * t];
        (hypot(q[0] - p[0], q[1] - p[1]), i, q)
    };
    let (_, i, start) = (0..r.len()).map(foot).min_by(|a, b| a.0.total_cmp(&b.0)).ok_or(Fault::Invalid)?;
    // halka kesim noktasından başlatılır
    let mut ring: Ring = vec![start];
    ring.extend((1..=r.len()).map(|k| r[(i + k) % r.len()]).filter(|q| *q != start));
    let total = s.area();
    let mut out = vec![];
    let mut sum = 0.0;
    for want in sizes {
        sum += want;
        if sum > total * (1.0 + 1e-9) {
            return Err(Fault::TooMuch(total));
        }
        if sum >= total * (1.0 - 1e-9) {
            break;
        }
        let mut done = 0.0;
        let k = (1..ring.len() - 1).find_map(|k| {
            let t = area(&[start, ring[k], ring[k + 1]]);
            if t > 0.0 && done + t >= *want {
                return Some((k, (want - done) / t));
            }
            done += t;
            None
        });
        let (k, t) = k.ok_or(Fault::Unseen)?;
        let (a, b) = (ring[k], ring[k + 1]);
        let q = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        // kesen parselin içinde kalmalı
        let crossed = (1..ring.len() - 1).filter(|j| *j != k).any(|j| crosses([start, q], [ring[j], ring[j + 1]]));
        if crossed || !inside(&ring, [(start[0] + q[0]) / 2.0, (start[1] + q[1]) / 2.0]) {
            return Err(Fault::Unseen);
        }
        let mut piece = ring[..=k].to_vec();
        piece.push(q);
        out.extend(Shape::new(vec![piece]).map(|s| vec![s]));
        ring.splice(1..=k, [q]);
    }
    out.extend(Shape::new(vec![ring]).map(|s| vec![s]));
    Ok(out)
}

fn crosses(a: [P2; 2], b: [P2; 2]) -> bool {
    let side = |l: [P2; 2], p: P2| pegax_geom::predicates::orient2d(l[0], l[1], p);
    side(a, b[0]) * side(a, b[1]) < 0.0 && side(b, a[0]) * side(b, a[1]) < 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(r: &[P2]) -> Shape {
        Shape::new(vec![r.iter().map(|p| [p[0] + 465_000.0, p[1] + 4_204_000.0]).collect()]).unwrap()
    }
    fn at(x: f64, y: f64) -> P2 {
        [465_000.0 + x, 4_204_000.0 + y]
    }
    fn areas(p: &[Vec<Shape>]) -> Vec<f64> {
        p.iter().map(|s| s.iter().map(Shape::area).sum()).collect()
    }
    fn close(a: &[f64], b: &[f64]) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-4), "{a:?} {b:?}");
    }

    #[test]
    fn trapezoid_by_the_textbook() {
        // tabanları 60 ve 40, yüksekliği 30 olan yamuk; tabana koşut kesenle 600 m²: a² = 60² − 2·600·(60 − 40)/30 = 2800
        let s = shape(&[[0.0, 0.0], [60.0, 0.0], [50.0, 30.0], [10.0, 30.0]]);
        let p = split(&s, [at(0.0, 0.0), at(60.0, 0.0)], Way::Parallel, By::Areas, &[600.0]).unwrap();
        close(&areas(&p), &[600.0, 900.0]);
        let h = p[0][0].bounds();
        assert!((h[3] - 4_204_000.0 - (60.0 - 2800f64.sqrt()) / (20.0 / 30.0)).abs() < 1e-6);
        // başlangıç, doğrunun çizildiği yandır; yönü önemsizdir
        let p = split(&s, [at(60.0, 31.0), at(0.0, 31.0)], Way::Parallel, By::Areas, &[600.0]).unwrap();
        assert!((p[0][0].bounds()[3] - 4_204_030.0).abs() < 1e-6);
    }

    #[test]
    fn frontage_and_equal_parts() {
        let s = shape(&[[0.0, 0.0], [50.0, 0.0], [50.0, 20.0], [0.0, 20.0]]);
        let front = [at(0.0, 0.0), at(10.0, 0.0)];
        close(&areas(&split(&s, front, Way::Across, By::Widths, &[15.0, 15.0]).unwrap()), &[300.0, 300.0, 400.0]);
        close(&areas(&split(&s, front, Way::Across, By::Count, &[4.0]).unwrap()), &[250.0; 4]);
        // tam bölünürse artan parça kalmaz
        close(&areas(&split(&s, front, Way::Across, By::Areas, &[500.0, 500.0]).unwrap()), &[500.0; 2]);
        assert_eq!(split(&s, front, Way::Across, By::Areas, &[900.0, 200.0]).unwrap_err(), Fault::TooMuch(s.area()));
        assert_eq!(split(&s, front, Way::Across, By::Widths, &[60.0]).unwrap_err(), Fault::TooMuch(50.0));
        assert_eq!(split(&s, front, Way::Across, By::Count, &[1.0]).unwrap_err(), Fault::Invalid);
    }

    #[test]
    fn from_a_boundary_point() {
        let s = shape(&[[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]]);
        // köşeden: üçgen 40·15/2 = 300
        let p = split(&s, [at(-0.2, -0.1); 2], Way::Point, By::Areas, &[300.0]).unwrap();
        close(&areas(&p), &[300.0, 900.0]);
        assert!(p[0][0].0[0].iter().any(|q| (q[1] - 4_204_015.0).abs() < 1e-6 && (q[0] - 465_040.0).abs() < 1e-6));
        close(&areas(&split(&s, [at(20.0, 0.0); 2], Way::Point, By::Count, &[5.0]).unwrap()), &[240.0; 5]);
        // görülmeyen köşenin arkası
        let l = shape(&[[0.0, 0.0], [30.0, 0.0], [30.0, 10.0], [10.0, 10.0], [10.0, 30.0], [0.0, 30.0]]);
        assert_eq!(split(&l, [at(30.0, 0.0); 2], Way::Point, By::Areas, &[150.0]).unwrap_err(), Fault::Unseen);
    }

    #[test]
    fn concave_and_holed() {
        // U: yatay kesen iki kolu ayırır
        let u = shape(&[[0.0, 0.0], [30.0, 0.0], [30.0, 20.0], [20.0, 20.0], [20.0, 5.0], [10.0, 5.0], [10.0, 20.0], [0.0, 20.0]]);
        let p = split(&u, [at(0.0, 0.0), at(1.0, 0.0)], Way::Parallel, By::Areas, &[250.0]).unwrap();
        close(&areas(&p), &[250.0, 200.0]);
        assert_eq!((p[0].len(), p[1].len()), (1, 2));
        let ring = |a: f64, b: f64| vec![at(a, a), at(b, a), at(b, b), at(a, b)];
        let s = Shape::new(vec![ring(0.0, 30.0), ring(10.0, 20.0)]).unwrap();
        let p = split(&s, [at(0.0, 0.0), at(1.0, 0.0)], Way::Parallel, By::Count, &[2.0]).unwrap();
        close(&areas(&p), &[400.0; 2]);
        assert!((p[0][0].bounds()[3] - 4_204_015.0).abs() < 1e-6);
    }
}
