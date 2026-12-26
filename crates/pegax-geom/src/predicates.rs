//! Sağlam predikatlar: işaret, yuvarlama hatasından bağımsız kesindir (Shewchuk uyarlamalı aritmetiği, `robust`).

use robust::Coord;

/// a→b→c dönüşü: > 0 saat yönünün tersi, < 0 saat yönü, tam 0 doğrusal.
#[inline]
pub fn orient2d(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    robust::orient2d(co(a), co(b), co(c))
}

/// d, (saat yönü tersine sıralı) a,b,c üçgeninin çevrel çemberi içindeyse > 0, dışındaysa < 0, üzerindeyse 0.
#[inline]
pub fn incircle(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    robust::incircle(co(a), co(b), co(c), co(d))
}

fn co(p: [f64; 2]) -> Coord<f64> {
    Coord { x: p[0], y: p[1] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_basic() {
        assert!(orient2d([0.0, 0.0], [1.0, 0.0], [0.0, 1.0]) > 0.0);
        assert!(orient2d([0.0, 0.0], [0.0, 1.0], [1.0, 0.0]) < 0.0);
    }

    /// Klasik kırılma örneği: (12,12) ve (24,24) doğrusu yakınında, 2^-53 adımlı noktalar.
    /// Düz kayan nokta determinantı burada yanlış işaret verir; tam tamsayı aritmetiği referanstır.
    #[test]
    fn orientation_near_degenerate_matches_exact_integer_arithmetic() {
        let u = 2f64.powi(-53);
        let mut naive_wrong = 0;
        for i in 0..64i128 {
            for j in 0..64i128 {
                let a = [0.5 + i as f64 * u, 0.5 + j as f64 * u];
                let r = orient2d(a, [12.0, 12.0], [24.0, 24.0]);
                // 2^53 ile ölçeklenmiş tam determinant: (bx-ax)(cy-ay)-(by-ay)(cx-ax)
                let k = 1i128 << 53;
                let (ax, ay) = (k / 2 + i, k / 2 + j);
                let exact = (12 * k - ax) * (24 * k - ay) - (12 * k - ay) * (24 * k - ax);
                assert_eq!(r.partial_cmp(&0.0), Some(exact.cmp(&0)), "i={i} j={j}");
                let n = (12.0 - a[0]) * (24.0 - a[1]) - (12.0 - a[1]) * (24.0 - a[0]);
                if n.partial_cmp(&0.0) != Some(exact.cmp(&0)) {
                    naive_wrong += 1;
                }
            }
        }
        assert!(naive_wrong > 0, "test örneği artık zor değil");
    }

    #[test]
    fn incircle_basic() {
        let (a, b, c) = ([1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]);
        assert!(incircle(a, b, c, [0.0, 0.0]) > 0.0);
        assert!(incircle(a, b, c, [0.0, -2.0]) < 0.0);
        assert_eq!(incircle(a, b, c, [0.0, -1.0]), 0.0);
    }
}
