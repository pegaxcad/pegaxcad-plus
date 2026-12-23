//! Sayı çözücüler; olağan dışı girdilerde de hakemle (Kotlin `fastInt` / `fastD`) aynı sonucu verir.

use pegax_model::mtext::parse_f64;

fn strip(s: &str) -> &str {
    s.trim_matches(|c: char| c <= ' ')
}

/// Tam sayı (en çok 9 hane); değilse `None`.
pub fn int(s: &str) -> Option<i32> {
    let s = strip(s).as_bytes();
    let (neg, d) = match s.first()? {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    if d.is_empty() || d.len() > 9 {
        return None;
    }
    let mut v = 0i32;
    for c in d {
        if !c.is_ascii_digit() {
            return None;
        }
        v = v * 10 + (c - b'0') as i32;
    }
    Some(if neg { -v } else { v })
}

const POW10: [f64; 23] =
    [1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22];

/// Ondalık sayı. Olağan biçim ("[-]123.456") tek bölmeyle doğru yuvarlanır; diğerleri tam çözücüye gider.
pub fn real(s: &str) -> Option<f64> {
    let s = strip(s);
    let b = s.as_bytes();
    let mut i = 0;
    let neg = b.first() == Some(&b'-');
    if neg || b.first() == Some(&b'+') {
        i = 1;
    }
    let (mut m, mut digits, mut scale, mut dot, mut any) = (0i64, 0, 0i32, false, false);
    while let Some(&c) = b.get(i) {
        if c.is_ascii_digit() {
            any = true;
            if digits < 18 {
                m = m * 10 + (c - b'0') as i64;
                digits += 1;
                scale += dot as i32;
            } else if !dot {
                scale -= 1;
            }
        } else if c == b'.' && !dot {
            dot = true;
        } else {
            break;
        }
        i += 1;
    }
    if !any {
        return None;
    }
    if i < b.len() || m >= 1 << 53 || !(-22..=22).contains(&scale) {
        return parse_f64(s);
    }
    let v = if scale >= 0 { m as f64 / POW10[scale as usize] } else { m as f64 * POW10[-scale as usize] };
    Some(if neg { -v } else { v })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers() {
        assert_eq!(int("  70\r"), Some(70));
        assert_eq!(int("-3"), Some(-3));
        assert_eq!((int(""), int("1.0"), int("1234567890"), int("-")), (None, None, None, None));
    }

    #[test]
    fn reals_match_exact_parser() {
        for s in
            ["434077.4745804798", "-0.1", "4188031.270115923", "1e-7", "2.112904634703292E+29", "123456789012345678901234.5", ".5", "7."]
        {
            assert_eq!(real(s), s.parse().ok(), "{s}");
        }
        assert_eq!(real(" 1.5D "), Some(1.5));
        assert_eq!((real("abc"), real("1,5"), real("inf"), real("NaN"), real("")), (None, None, None, None, None));
    }
}
