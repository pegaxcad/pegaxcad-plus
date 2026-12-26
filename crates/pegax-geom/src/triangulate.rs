//! Basit çokgen üçgenleme (kulak kırpma). Şartname: `kaynak/kotlin/Triangulate.kt`.

fn cross(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Bu köşe sayısının üstünde yelpaze (fan) üçgenlemesine düşülür.
pub const MAX_VERTS: usize = 6000;

/// Girdi: x,y çiftleri (kapanış noktası tekrarlanmış olabilir). Çıktı: üçgen köşe indisleri.
pub fn ear_clip(xy: &[f64]) -> Vec<u32> {
    let p = |i: u32| [xy[2 * i as usize], xy[2 * i as usize + 1]];
    let same = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    let mut n = xy.len() / 2;
    if n >= 2 && xy[0] == xy[2 * n - 2] && xy[1] == xy[2 * n - 1] {
        n -= 1; // kapanışı at
    }
    if n < 3 {
        return vec![];
    }
    // ardışık çakışık noktaları ayıkla
    let mut v: Vec<u32> = Vec::with_capacity(n);
    for i in 0..n as u32 {
        if v.last().is_some_and(|&l| same(p(l), p(i))) {
            continue;
        }
        v.push(i);
    }
    if v.len() >= 2 && same(p(v[0]), p(v[v.len() - 1])) {
        v.pop();
    }
    let n = v.len();
    if n < 3 {
        return vec![];
    }
    if n > MAX_VERTS {
        return (1..n - 1).flat_map(|k| [v[0], v[k], v[k + 1]]).collect();
    }
    // yön: saat tersi olsun
    let mut area = 0.0;
    for k in 0..n {
        let (a, b) = (p(v[k]), p(v[(k + 1) % n]));
        area += a[0] * b[1] - b[0] * a[1];
    }
    if area < 0.0 {
        v.reverse();
    }
    let mut out = Vec::with_capacity((n - 2) * 3);
    let mut i = 0usize;
    let mut since_ear = 0usize;
    while v.len() > 3 {
        let m = v.len();
        let (ia, ib, ic) = (v[(i + m - 1) % m], v[i % m], v[(i + 1) % m]);
        let (a, b, c) = (p(ia), p(ib), p(ic));
        if cross(a, b, c).abs() < 1e-12 * (1.0 + a[0].abs() + a[1].abs()) {
            // doğrusal / sıfır alanlı köşe (köprü uçları): üçgen üretmeden çıkar
            v.remove(i % m);
            if i >= v.len() {
                i = 0;
            }
            since_ear = 0;
            continue;
        }
        if is_ear(xy, &v, ia, ib, ic) {
            out.extend([ia, ib, ic]);
            v.remove(i % m);
            if i >= v.len() {
                i = 0;
            }
            since_ear = 0;
        } else {
            i = (i + 1) % m;
            since_ear += 1;
            if since_ear > m {
                break; // kulak kalmadı (kendini kesen çokgen): taşma yapmadan bırak
            }
        }
    }
    if v.len() == 3 && cross(p(v[0]), p(v[1]), p(v[2])) > 0.0 {
        out.extend_from_slice(&v);
    }
    out
}

fn is_ear(xy: &[f64], v: &[u32], ia: u32, ib: u32, ic: u32) -> bool {
    let p = |i: u32| [xy[2 * i as usize], xy[2 * i as usize + 1]];
    let (a, b, c) = (p(ia), p(ib), p(ic));
    if cross(a, b, c) <= 1e-12 {
        return false; // içbükey köşe
    }
    let eps = 1e-9 * (1.0 + a[0].abs() + a[1].abs());
    let near = |q: [f64; 2], r: [f64; 2]| (q[0] - r[0]).abs() < eps && (q[1] - r[1]).abs() < eps;
    for &k in v {
        if k == ia || k == ib || k == ic {
            continue;
        }
        let q = p(k);
        // köşelerle çakışan noktalar (köprülü delik) kulağı engellemez
        if near(q, a) || near(q, b) || near(q, c) {
            continue;
        }
        if cross(a, b, q) > eps && cross(b, c, q) > eps && cross(c, a, q) > eps {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(xy: &[f64], t: &[u32]) -> f64 {
        let p = |i: u32| [xy[2 * i as usize], xy[2 * i as usize + 1]];
        t.chunks(3).map(|t| cross(p(t[0]), p(t[1]), p(t[2])) / 2.0).sum()
    }

    #[test]
    fn concave_polygon_area_is_preserved() {
        // L biçimi (alan 3), saat yönünde ve kapanış tekrarlı
        let l = [0.0, 0.0, 0.0, 2.0, 1.0, 2.0, 1.0, 1.0, 2.0, 1.0, 2.0, 0.0, 0.0, 0.0];
        let t = ear_clip(&l);
        assert_eq!(t.len(), 12);
        assert!((area(&l, &t) - 3.0).abs() < 1e-12);
    }

    #[test]
    fn degenerate_input() {
        assert!(ear_clip(&[0.0, 0.0, 1.0, 1.0]).is_empty());
        assert!(ear_clip(&[0.0, 0.0, 1.0, 1.0, 2.0, 2.0]).is_empty());
    }
}
