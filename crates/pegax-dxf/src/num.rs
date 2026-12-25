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

/// Java `"%.6f"`: en kısa ondalık gösterim yarım yukarı yuvarlanır (Rust ikili değeri yuvarlar).
pub fn fixed6(v: f64) -> String {
    let e = format!("{:e}", v.abs());
    let (m, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: Vec<u8> = m.bytes().filter(|b| *b != b'.').map(|b| b - b'0').collect();
    // milyonda bir biriminde tam sayı; digits[k] basamağı 10^(exp + 6 − k)
    let mut n: Vec<u8> =
        (0..=(exp + 6).max(0)).map(|k| if exp + 6 < 0 { 0 } else { digits.get(k as usize).copied().unwrap_or(0) }).collect();
    let cut = exp + 7;
    if cut >= 0 && digits.get(cut as usize).is_some_and(|d| *d >= 5) {
        let mut k = n.len();
        loop {
            if k == 0 {
                n.insert(0, 1);
                break;
            }
            k -= 1;
            if n[k] < 9 {
                n[k] += 1;
                break;
            }
            n[k] = 0;
        }
    }
    while n.len() < 7 {
        n.insert(0, 0);
    }
    let s: String = n.iter().map(|d| (d + b'0') as char).collect();
    let (int, frac) = s.split_at(s.len() - 6);
    let int = int.trim_start_matches('0');
    format!("{}{}.{frac}", if v.is_sign_negative() { "-" } else { "" }, if int.is_empty() { "0" } else { int })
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

    #[test]
    fn fixed_notation_rounds_shortest_decimal_half_up() {
        let cases = [
            (0.0, "0.000000"),
            (-0.0, "-0.000000"),
            (1.0000005, "1.000001"), // ikili değeri 1.00000049999…
            (0.0000005, "0.000001"),
            (0.00000049, "0.000000"),
            (999.9999996, "1000.000000"),
            (434077.4745804798, "434077.474580"),
            (-12.5, "-12.500000"),
            (1e22, "10000000000000000000000.000000"),
        ];
        for (v, s) in cases {
            assert_eq!(fixed6(v), s);
        }
    }
}
