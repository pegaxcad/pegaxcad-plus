//! Çokgen içi testi ve parça kırpma (XCLIP). Çokgenler x,y,x,y… dizisidir.

/// Çift-tek kuralı.
pub fn in_poly(p: &[f64], x: f64, y: f64) -> bool {
    let n = p.len() / 2;
    let mut c = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (xi, yi, xj, yj) = (p[2 * i], p[2 * i + 1], p[2 * j], p[2 * j + 1]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            c = !c;
        }
        j = i;
    }
    c
}

/// Bütün sınırların içinde mi (iç içe XCLIP).
pub fn inside_all(clips: &[Vec<f64>], x: f64, y: f64) -> bool {
    clips.iter().all(|c| in_poly(c, x, y))
}

/// Parçanın sınırların hepsinin içinde kalan aralıkları: (t0, t1) çiftleri.
pub fn clip_segment(clips: &[Vec<f64>], ax: f64, ay: f64, bx: f64, by: f64) -> Vec<(f64, f64)> {
    let mut ts = vec![0.0, 1.0];
    let (dx, dy) = (bx - ax, by - ay);
    for c in clips {
        let len = c.len();
        for i in 0..len / 2 {
            let (px, py) = (c[2 * i], c[2 * i + 1]);
            let (qx, qy) = (c[(2 * i + 2) % len], c[(2 * i + 3) % len]);
            let (ex, ey) = (qx - px, qy - py);
            let den = dx * ey - dy * ex;
            if den.abs() < 1e-15 {
                continue;
            }
            let t = ((px - ax) * ey - (py - ay) * ex) / den;
            let u = ((px - ax) * dy - (py - ay) * dx) / den;
            if t > 0.0 && t < 1.0 && (0.0..=1.0).contains(&u) {
                ts.push(t);
            }
        }
    }
    ts.sort_by(f64::total_cmp);
    let mut out: Vec<(f64, f64)> = Vec::new();
    for w in ts.windows(2) {
        let (t0, t1) = (w[0], w[1]);
        if t1 - t0 < 1e-12 {
            continue;
        }
        let tm = (t0 + t1) / 2.0;
        if !inside_all(clips, ax + dx * tm, ay + dy * tm) {
            continue;
        }
        match out.last_mut() {
            Some(l) if (l.1 - t0).abs() < 1e-12 => l.1 = t1,
            _ => out.push((t0, t1)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_through_square() {
        let sq = vec![vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0]];
        assert_eq!(clip_segment(&sq, -1.0, 0.5, 3.0, 0.5), vec![(0.25, 0.5)]);
        assert_eq!(clip_segment(&sq, 0.25, 0.5, 0.75, 0.5), vec![(0.0, 1.0)]);
        assert!(clip_segment(&sq, 2.0, 2.0, 3.0, 3.0).is_empty());
    }

    #[test]
    fn concave_polygon_gives_two_pieces() {
        // U biçimi
        let u = vec![vec![0.0, 0.0, 3.0, 0.0, 3.0, 2.0, 2.0, 2.0, 2.0, 1.0, 1.0, 1.0, 1.0, 2.0, 0.0, 2.0]];
        let r = clip_segment(&u, -1.0, 1.5, 4.0, 1.5);
        assert_eq!(r.len(), 2);
        assert!((r[0].0 - 0.2).abs() < 1e-15 && (r[1].1 - 0.8).abs() < 1e-15);
    }
}
