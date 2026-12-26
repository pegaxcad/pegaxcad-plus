//! Yay ve bulge açılımı (tam çember 72 parça).

use crate::math::{atan, atan2, cos, hypot, sin, to_radians};
use std::f64::consts::PI;

/// Merkez, yarıçap ve derece cinsinden başlangıç–bitişten x,y… noktaları. Tam çemberde kapanış noktası yazılmaz.
pub fn arc_points(cx: f64, cy: f64, r: f64, start_deg: f64, end_deg: f64) -> Vec<f64> {
    let sweep = end_deg - start_deg;
    let steps = ((sweep.abs() / 360.0 * 72.0).ceil() as i32).max(4);
    let full = (sweep.abs() - 360.0).abs() < 1e-9;
    let count = if full { steps } else { steps.saturating_add(1) };
    let mut out = Vec::with_capacity(count as usize * 2);
    for i in 0..count {
        let a = to_radians(start_deg + sweep * i as f64 / steps as f64);
        out.push(cx + r * cos(a));
        out.push(cy + r * sin(a));
    }
    out
}

/// Bulge'lı parçanın **ara** noktaları (uçlar hariç) `out`'a eklenir. bulge = tan(açı/4), + saat yönü tersi.
pub fn bulge_arc(x1: f64, y1: f64, x2: f64, y2: f64, b: f64, out: &mut Vec<f64>) {
    let k = (1.0 - b * b) / (4.0 * b);
    let cx = (x1 + x2) / 2.0 - (y2 - y1) * k;
    let cy = (y1 + y2) / 2.0 + (x2 - x1) * k;
    let r = hypot(x1 - cx, y1 - cy);
    let a0 = atan2(y1 - cy, x1 - cx);
    let sweep = 4.0 * atan(b);
    let steps = ((sweep.abs() / (2.0 * PI) * 72.0).ceil() as i32).max(2);
    for i in 1..steps {
        let a = a0 + sweep * i as f64 / steps as f64;
        out.push(cx + r * cos(a));
        out.push(cy + r * sin(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_circle_and_quarter() {
        let c = arc_points(0.0, 0.0, 2.0, 0.0, 360.0);
        assert_eq!(c.len(), 144);
        for p in c.chunks(2) {
            assert!((p[0].hypot(p[1]) - 2.0).abs() < 1e-14);
        }
        let q = arc_points(10.0, 20.0, 1.0, 0.0, 90.0);
        assert_eq!(q.len(), 38); // 18 parça, 19 nokta
        assert!((q[36] - 10.0).abs() < 1e-15 && (q[37] - 21.0).abs() < 1e-15);
    }

    /// bulge = 1: yarım çember. (0,0)→(2,0), saat yönü tersine: merkez (1,0), alttan geçer.
    #[test]
    fn half_circle_bulge() {
        let mut o = vec![];
        bulge_arc(0.0, 0.0, 2.0, 0.0, 1.0, &mut o);
        assert_eq!(o.len(), 35 * 2);
        for p in o.chunks(2) {
            assert!(((p[0] - 1.0).hypot(p[1]) - 1.0).abs() < 1e-14);
            assert!(p[1] < 0.0);
        }
        assert!((o[34] - 1.0).abs() < 1e-14 && (o[35] + 1.0).abs() < 1e-14); // orta nokta (1,−1)
    }

    /// Çeyrek yay: bulge = tan(22,5°), (1,0)→(0,1) merkez (0,0).
    #[test]
    fn quarter_bulge_center() {
        let mut o = vec![];
        bulge_arc(1.0, 0.0, 0.0, 1.0, (PI / 8.0).tan(), &mut o);
        for p in o.chunks(2) {
            assert!((p[0].hypot(p[1]) - 1.0).abs() < 1e-14);
        }
    }
}
