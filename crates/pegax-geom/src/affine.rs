use crate::math::{atan2, cos, sin, to_degrees, to_radians};

/// 2B afin dönüşüm: x' = a·x + c·y + e ; y' = b·x + d·y + f
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Affine {
    pub const IDENTITY: Affine = Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, e: 0.0, f: 0.0 };

    #[inline]
    pub fn x(&self, px: f64, py: f64) -> f64 {
        self.a * px + self.c * py + self.e
    }
    #[inline]
    pub fn y(&self, px: f64, py: f64) -> f64 {
        self.b * px + self.d * py + self.f
    }

    /// Önce `o`, sonra bu dönüşüm uygulanır.
    pub fn then(&self, o: &Affine) -> Affine {
        Affine {
            a: self.a * o.a + self.c * o.b,
            b: self.b * o.a + self.d * o.b,
            c: self.a * o.c + self.c * o.d,
            d: self.b * o.c + self.d * o.d,
            e: self.a * o.e + self.c * o.f + self.e,
            f: self.b * o.e + self.d * o.f + self.f,
        }
    }

    /// Alan ölçeğinin karekökü (yazı yüksekliği, desen ölçeği).
    pub fn inverse(&self) -> Option<Affine> {
        let k = self.a * self.d - self.b * self.c;
        if k == 0.0 || !k.is_finite() {
            return None;
        }
        let (a, b, c, d) = (self.d / k, -self.b / k, -self.c / k, self.a / k);
        Some(Affine { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) })
    }
    pub fn scale(&self) -> f64 {
        (self.a * self.d - self.b * self.c).abs().sqrt()
    }
    pub fn rot_deg(&self) -> f64 {
        to_degrees(atan2(self.b, self.a))
    }

    pub fn translate(x: f64, y: f64) -> Affine {
        Affine { e: x, f: y, ..Self::IDENTITY }
    }
    pub fn scaling(sx: f64, sy: f64) -> Affine {
        Affine { a: sx, d: sy, ..Self::IDENTITY }
    }
    pub fn rotate(deg: f64) -> Affine {
        let r = to_radians(deg);
        let (cs, sn) = (cos(r), sin(r));
        Affine { a: cs, b: sn, c: -sn, d: cs, e: 0.0, f: 0.0 }
    }

    /// Nesne koordinat sistemi (OCS) → dünya, AutoCAD'in keyfi eksen algoritmasıyla; `z` = nesnenin kotu.
    /// Normal (0,0,−1) için x aynalanır; hafif eğik normallerde (kopyalanmış bloklar) doğru konum.
    pub fn ocs(n: [f64; 3], z: f64) -> Affine {
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l.is_nan() || l <= 1e-12 {
            return Self::IDENTITY;
        }
        let (nx, ny, nz) = (n[0] / l, n[1] / l, n[2] / l);
        // Ax = (|nx|,|ny| < 1/64 ise Wy, değilse Wz) × N
        let (mut ax, mut ay, mut az) = if nx.abs() < 1.0 / 64.0 && ny.abs() < 1.0 / 64.0 { (nz, 0.0, -nx) } else { (-ny, nx, 0.0) };
        let la = (ax * ax + ay * ay + az * az).sqrt();
        ax /= la;
        ay /= la;
        az /= la;
        // Ay = N × Ax
        let (bx, by) = (ny * az - nz * ay, nz * ax - nx * az);
        Affine { a: ax, b: ay, c: bx, d: by, e: nx * z, f: ny * z }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composition_order() {
        let t = Affine::translate(10.0, 0.0).then(&Affine::rotate(90.0)); // önce döndür, sonra ötele
        assert!((t.x(1.0, 0.0) - 10.0).abs() < 1e-15);
        assert!((t.y(1.0, 0.0) - 1.0).abs() < 1e-15);
        assert!((t.rot_deg() - 90.0).abs() < 1e-12);
        assert!((Affine::scaling(2.0, 8.0).scale() - 4.0).abs() < 1e-15);
    }

    #[test]
    fn ocs_reference_cases() {
        assert_eq!(Affine::ocs([0.0, 0.0, 1.0], 5.0), Affine::IDENTITY);
        let m = Affine::ocs([0.0, 0.0, -1.0], 0.0); // ayna
        assert_eq!((m.x(3.0, 4.0), m.y(3.0, 4.0)), (-3.0, 4.0));
        // N = +X: Ax = +Y, Ay = +Z → plan görünüşünde (u,v) → (kot, u)
        let s = Affine::ocs([1.0, 0.0, 0.0], 7.0);
        assert_eq!((s.x(3.0, 4.0), s.y(3.0, 4.0)), (7.0, 3.0));
    }
}
