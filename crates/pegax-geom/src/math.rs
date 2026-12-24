//! Platformdan bağımsız temel fonksiyonlar.
//!
//! `f64::sin` gibi std fonksiyonları işletim sisteminin libm'ine gider ve son bitte platforma göre değişebilir.
//! Aynı çizim Windows, Linux ve Android'de bit düzeyinde aynı sonucu versin diye fdlibm türevi saf Rust `libm`
//! kullanılır. Kotlin hakemi de fdlibm ile çalıştırılır (`referans/calistir.sh`).

pub use libm::{acos, asin, atan, atan2, exp, pow, tan};

/// Doğal logaritma, fdlibm `e_log.c`. `libm::log` indirgemesi farklıdır, değerlerin ~%2'sinde son biti ayrılır.
///
/// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved. Developed at SunSoft, a Sun Microsystems, Inc.
/// business. Permission to use, copy, modify, and distribute this software is freely granted, provided that this
/// notice is preserved.
#[allow(clippy::excessive_precision)]
pub fn ln(x: f64) -> f64 {
    const LN2_HI: f64 = 6.93147180369123816490e-01;
    const LN2_LO: f64 = 1.90821492927058770002e-10;
    const L: [f64; 7] = [
        6.666666666666735130e-01,
        3.999999999940941908e-01,
        2.857142874366239149e-01,
        2.222219843214978396e-01,
        1.818357216161805012e-01,
        1.531383769920937332e-01,
        1.479819860511658591e-01,
    ];
    if !x.is_normal() || x < 0.0 {
        return libm::log(x);
    }
    let hx = hi(x) & 0x000f_ffff;
    let i = (hx + 0x95f64) & 0x10_0000;
    let k = ((hi(x) >> 20) - 1023 + (i >> 20)) as f64;
    let f = with_hi(x, hx | (i ^ 0x3ff0_0000)) - 1.0;
    if 0x000f_ffff & (2 + hx) < 3 {
        // |f| < 2^-20
        if f == 0.0 {
            return k * LN2_HI + k * LN2_LO;
        }
        let r = f * f * (0.5 - 0.33333333333333333 * f);
        return if k == 0.0 { f - r } else { k * LN2_HI - ((r - k * LN2_LO) - f) };
    }
    let s = f / (2.0 + f);
    let z = s * s;
    let w = z * z;
    let r = z * (L[0] + w * (L[2] + w * (L[4] + w * L[6]))) + w * (L[1] + w * (L[3] + w * L[5]));
    if (hx - 0x6147a) | (0x6b851 - hx) > 0 {
        let half = 0.5 * f * f;
        if k == 0.0 {
            f - (half - s * (half + r))
        } else {
            k * LN2_HI - ((half - (s * (half + r) + k * LN2_LO)) - f)
        }
    } else if k == 0.0 {
        f - s * (f - r)
    } else {
        k * LN2_HI - ((s * (f - r) - k * LN2_LO) - f)
    }
}

/// Hiperbolik sinüs, fdlibm `e_sinh.c` biçimiyle (|x| < 22).
pub fn sinh(x: f64) -> f64 {
    let a = x.abs();
    if !(3.725290298461914e-9..22.0).contains(&a) {
        return if a < 1.0 { x } else { libm::sinh(x) };
    }
    let h = 0.5f64.copysign(x);
    let t = libm::expm1(a);
    if a < 1.0 {
        h * (2.0 * t - t * t / (t + 1.0))
    } else {
        h * (t + t / (t + 1.0))
    }
}

/// Hiperbolik kosinüs, fdlibm `e_cosh.c` biçimiyle (|x| < 22).
pub fn cosh(x: f64) -> f64 {
    let a = x.abs();
    if a < 0.5 * std::f64::consts::LN_2 {
        let t = libm::expm1(a);
        let w = 1.0 + t;
        return if a < 2.7755575615628914e-17 { w } else { 1.0 + (t * t) / (w + w) };
    }
    if a < 22.0 {
        let t = exp(a);
        return 0.5 * t + 0.5 / t;
    }
    libm::cosh(x)
}

/// Kotlin `kotlin.math.atanh`.
pub fn atanh(x: f64) -> f64 {
    let (b2, bn) = (f64::EPSILON.sqrt(), f64::EPSILON.sqrt().sqrt());
    if x.abs() < bn {
        return if x.abs() > b2 { x + (x * x * x) / 3.0 } else { x };
    }
    ln((1.0 + x) / (1.0 - x)) / 2.0
}

/// Java `Math.toRadians` (JDK 9+) ile aynı çarpan.
#[inline]
pub fn to_radians(deg: f64) -> f64 {
    deg * 0.017453292519943295
}

/// Java `Math.toDegrees` (JDK 9+) ile aynı çarpan.
#[inline]
pub fn to_degrees(rad: f64) -> f64 {
    rad * 57.29577951308232
}

fn hi(x: f64) -> i32 {
    (x.to_bits() >> 32) as i32
}
fn with_hi(x: f64, h: i32) -> f64 {
    f64::from_bits((x.to_bits() & 0xffff_ffff) | ((h as u32 as u64) << 32))
}

/// Sinüs, fdlibm (`s_sin.c`, `k_sin.c`, `k_cos.c`, `e_rem_pio2.c`). `libm::sin` çekirdeği sonradan değişmiş bir biçimdir
/// ve değerlerin ~%1'inde son biti farklıdır; f32'ye yuvarlanınca hakemle görünür fark doğuruyordu.
///
/// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved. Developed at SunSoft, a Sun Microsystems, Inc.
/// business. Permission to use, copy, modify, and distribute this software is freely granted, provided that this
/// notice is preserved.
pub fn sin(x: f64) -> f64 {
    match reduce(x) {
        None => libm::sin(x),
        Some((n, y, t)) => match n & 3 {
            0 => k_sin(y, t),
            1 => k_cos(y, t),
            2 => -k_sin(y, t),
            _ => -k_cos(y, t),
        },
    }
}

/// Kosinüs; bkz. [`sin`].
pub fn cos(x: f64) -> f64 {
    match reduce(x) {
        None => libm::cos(x),
        Some((n, y, t)) => match n & 3 {
            0 => k_cos(y, t),
            1 => -k_sin(y, t),
            2 => -k_cos(y, t),
            _ => k_sin(y, t),
        },
    }
}

/// x = n·π/2 + (y + t), |y| ≤ π/4. |x| > 2^19·π/2 ya da sonlu değilse `None`.
#[allow(clippy::excessive_precision)]
fn reduce(x: f64) -> Option<(i32, f64, f64)> {
    const PIO2_1: f64 = 1.57079632673412561417e+00;
    const PIO2_1T: f64 = 6.07710050650619224932e-11;
    const PIO2_2: f64 = 6.07710050630396597660e-11;
    const PIO2_2T: f64 = 2.02226624879595063154e-21;
    const PIO2_3: f64 = 2.02226624871116645580e-21;
    const PIO2_3T: f64 = 8.47842766036889956997e-32;
    let ix = hi(x) & 0x7fff_ffff;
    if ix <= 0x3fe9_21fb {
        return Some((0, x, 0.0));
    }
    if ix > 0x4139_21fb {
        return None;
    }
    let neg = x < 0.0;
    let a = x.abs();
    let (n, y0, y1);
    if ix < 0x4002_d97c {
        // |x| < 3π/4
        let mut z = a - PIO2_1;
        let mut tail = PIO2_1T;
        if ix == 0x3ff9_21fb {
            z -= PIO2_2;
            tail = PIO2_2T;
        }
        n = 1;
        y0 = z - tail;
        y1 = (z - y0) - tail;
    } else {
        n = (a * std::f64::consts::FRAC_2_PI + 0.5) as i32;
        let f = n as f64;
        let mut r = a - f * PIO2_1;
        let mut w = f * PIO2_1T;
        let mut y = r - w;
        // π/2 katına çok yakınsa sadeleşme kaybı daha uzun π ile giderilir
        if n >= 32 || ix == hi(f * std::f64::consts::FRAC_PI_2) {
            let lost = |y: f64| (ix >> 20) - ((hi(y) >> 20) & 0x7ff);
            if lost(y) > 16 {
                let t = r;
                w = f * PIO2_2;
                r = t - w;
                w = f * PIO2_2T - ((t - r) - w);
                y = r - w;
                if lost(y) > 49 {
                    let t = r;
                    w = f * PIO2_3;
                    r = t - w;
                    w = f * PIO2_3T - ((t - r) - w);
                    y = r - w;
                }
            }
        }
        y0 = y;
        y1 = (r - y) - w;
    }
    Some(if neg { (-n, -y0, -y1) } else { (n, y0, y1) })
}

#[allow(clippy::excessive_precision)]
fn k_sin(x: f64, y: f64) -> f64 {
    const S1: f64 = -1.66666666666666324348e-01;
    const S2: f64 = 8.33333333332248946124e-03;
    const S3: f64 = -1.98412698298579493134e-04;
    const S4: f64 = 2.75573137070700676789e-06;
    const S5: f64 = -2.50507602534068634195e-08;
    const S6: f64 = 1.58969099521155010221e-10;
    if hi(x) & 0x7fff_ffff < 0x3e40_0000 {
        return x; // |x| < 2^-27
    }
    let z = x * x;
    let v = z * x;
    let r = S2 + z * (S3 + z * (S4 + z * (S5 + z * S6)));
    if y == 0.0 {
        x + v * (S1 + z * r)
    } else {
        x - ((z * (0.5 * y - v * r) - y) - v * S1)
    }
}

#[allow(clippy::excessive_precision)]
fn k_cos(x: f64, y: f64) -> f64 {
    const C1: f64 = 4.16666666666666019037e-02;
    const C2: f64 = -1.38888888888741095749e-03;
    const C3: f64 = 2.48015872894767294178e-05;
    const C4: f64 = -2.75573143513906633035e-07;
    const C5: f64 = 2.08757232129817482790e-09;
    const C6: f64 = -1.13596475577881948265e-11;
    let ix = hi(x) & 0x7fff_ffff;
    if ix < 0x3e40_0000 {
        return 1.0;
    }
    let z = x * x;
    let r = z * (C1 + z * (C2 + z * (C3 + z * (C4 + z * (C5 + z * C6)))));
    if ix < 0x3fd3_3333 {
        return 1.0 - (0.5 * z - (z * r - x * y));
    }
    let qx = if ix > 0x3fe9_0000 { 0.28125 } else { with_hi(0.0, ix - 0x0020_0000) };
    let hz = 0.5 * z - qx;
    (1.0 - qx) - (hz - (z * r - x * y))
}

/// √(x²+y²), hata < 1 ulp. fdlibm `e_hypot.c` algoritması (`libm::hypot` başka bir yöntem kullanır, son biti farklıdır).
///
/// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved. Developed at SunSoft, a Sun Microsystems, Inc.
/// business. Permission to use, copy, modify, and distribute this software is freely granted, provided that this
/// notice is preserved.
pub fn hypot(x: f64, y: f64) -> f64 {
    let mut ha = hi(x) & 0x7fff_ffff;
    let mut hb = hi(y) & 0x7fff_ffff;
    let (mut a, mut b) = (x.abs(), y.abs());
    if hb > ha {
        std::mem::swap(&mut a, &mut b);
        std::mem::swap(&mut ha, &mut hb);
    }
    if ha - hb > 0x3c0_0000 {
        return a + b; // x/y > 2^60
    }
    let mut k = 0i32;
    if ha > 0x5f30_0000 {
        // a > 2^500
        if ha >= 0x7ff0_0000 {
            if x.is_infinite() || y.is_infinite() {
                return f64::INFINITY;
            }
            return a + b;
        }
        ha -= 0x2580_0000;
        hb -= 0x2580_0000;
        k += 600;
        a = with_hi(a, ha);
        b = with_hi(b, hb);
    }
    if hb < 0x20b0_0000 {
        // b < 2^-500
        if hb <= 0x000f_ffff {
            if b == 0.0 {
                return a;
            }
            let t1 = f64::from_bits(0x7fd0_0000_0000_0000); // 2^1022
            b *= t1;
            a *= t1;
            k -= 1022;
            if b > a {
                std::mem::swap(&mut a, &mut b);
            }
            ha = hi(a);
            hb = hi(b);
        } else {
            ha += 0x2580_0000;
            hb += 0x2580_0000;
            k -= 600;
            a = with_hi(a, ha);
            b = with_hi(b, hb);
        }
    }
    let mut w = a - b;
    if w > b {
        let t1 = with_hi(0.0, ha);
        let t2 = a - t1;
        w = (t1 * t1 - (b * (-b) - t2 * (a + t1))).sqrt();
    } else {
        a += a;
        let y1 = with_hi(0.0, hb);
        let y2 = b - y1;
        let t1 = with_hi(0.0, ha + 0x0010_0000);
        let t2 = a - t1;
        w = (t1 * y1 - (w * (-w) - (t1 * y2 + t2 * b))).sqrt();
    }
    if k != 0 {
        w * libm::scalbn(1.0, k)
    } else {
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hypot_reference_values() {
        assert_eq!(hypot(3.0, 4.0), 5.0);
        assert_eq!(hypot(-5.0, 12.0), 13.0);
        assert_eq!(hypot(0.0, 0.0), 0.0);
        assert_eq!(hypot(1.0, 1.0), std::f64::consts::SQRT_2);
        assert_eq!(hypot(3e300, 4e300), 5e300);
        assert!((hypot(3e-310, 4e-310) - 5e-310).abs() < 1e-322);
        assert_eq!(hypot(f64::INFINITY, f64::NAN), f64::INFINITY);
    }

    #[test]
    fn hypot_is_within_one_ulp_of_libm() {
        let mut s = 1u64;
        let mut r = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64 * 1000.0 - 500.0
        };
        for _ in 0..100_000 {
            let (x, y) = (r(), r());
            let d = hypot(x, y).to_bits() as i64 - libm::hypot(x, y).to_bits() as i64;
            assert!(d.abs() <= 1, "{x} {y}");
        }
    }

    /// Beklenen bitler Java `StrictMath` (fdlibm) çıktısıdır. İlk iki değerde `libm` crate'i son bitte ayrılır.
    #[test]
    fn sin_cos_match_fdlibm_bits() {
        assert_eq!(sin(1.9495327744776663), 0.9291325715340562);
        assert_eq!(cos(-3.786150567160852), -0.7993654705168693);
        assert_eq!((sin(0.0), cos(0.0)), (0.0, 1.0));
        assert!((sin(std::f64::consts::PI / 6.0) - 0.5).abs() < 1e-16);
        for i in -2000..2000 {
            let x = i as f64 * 0.37;
            assert!((sin(x) - libm::sin(x)).abs() < 2.3e-16 && (cos(x) - libm::cos(x)).abs() < 2.3e-16, "{x}");
        }
        assert_eq!(sin(1e9), libm::sin(1e9));
    }

    #[test]
    fn logarithm_and_hyperbolics() {
        // beklenen bitler Java `StrictMath`; `libm::log` ilkinde son bitte ayrılır
        assert_eq!(ln(0.667406724451111), -0.40435563712210815);
        assert_eq!((ln(1.0), ln(2.0), ln(f64::INFINITY)), (0.0, std::f64::consts::LN_2, f64::INFINITY));
        // 1'e çok yakın kol
        assert_eq!(ln(1.0000009), 8.999995950816341e-07);
        assert_eq!(ln(0.9999996), -4.000000800115236e-07);
        assert_eq!(ln(1.0000003), 2.9999995495312454e-07);
        assert!(ln(-1.0).is_nan() && ln(0.0) == f64::NEG_INFINITY);
        for i in 1..2000 {
            let x = i as f64 * 0.01 - 10.0;
            assert!((ln(x.exp()) - x).abs() < 1e-14 * (1.0 + x.abs()), "{x}");
            assert!((cosh(x) * cosh(x) - sinh(x) * sinh(x) - 1.0).abs() < 1e-14 * cosh(x) * cosh(x), "{x}");
        }
        for x in [0.0, 1e-9, 1e-5, 0.3, -0.7, 0.99] {
            assert!((atanh(x) - f64::atanh(x)).abs() < 1e-15, "{x}");
            assert!((sinh(x) - f64::sinh(x)).abs() < 1e-15 && (cosh(x) - f64::cosh(x)).abs() < 3e-16, "{x}");
        }
    }

    #[test]
    fn angle_conversion() {
        assert_eq!(to_radians(180.0), std::f64::consts::PI);
        assert_eq!(to_degrees(std::f64::consts::PI), 180.0);
    }
}
