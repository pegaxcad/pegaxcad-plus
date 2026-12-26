//! AutoCAD renk dizini (ACI). Renkler ARGB, `i32` (Kotlin motoruyla aynı gösterim).
//! Şartname: `kaynak/kotlin/AciPalette.kt`.

pub const WHITE: i32 = -1;

const BASE: [u32; 9] = [0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF, 0xFFFFFF, 0x414141, 0x808080];
const GRAYS: [u32; 6] = [0x333333, 0x505050, 0x696969, 0x828282, 0xBEBEBE, 0xFFFFFF];
const LEVELS: [f64; 5] = [255.0, 189.0, 129.0, 104.0, 79.0];

/// ACI 1–255 → opak ARGB; aralık dışı beyaz.
/// 1–9 temel renkler; 10–249 her 10'luk grup 15° ton adımı (çift doygun, tek pastel); 250–255 griler.
pub fn aci(i: i32) -> i32 {
    let rgb = match i {
        1..=9 => BASE[i as usize - 1],
        250..=255 => GRAYS[i as usize - 250],
        10..=249 => {
            let hue = (i / 10 - 1) as f64 * 15.0;
            // tam doygun ton: bileşenler 0, 63, 127, 191, 255 (parça parça doğrusal)
            let ch = |h0: f64| {
                let h = ((h0 % 360.0) + 360.0) % 360.0;
                match h {
                    h if h < 60.0 => 255.0,
                    h if h < 120.0 => 255.0 * (120.0 - h) / 60.0,
                    h if h < 240.0 => 0.0,
                    h if h < 300.0 => 255.0 * (h - 240.0) / 60.0,
                    _ => 255.0,
                }
            };
            let d = i % 10;
            let v = LEVELS[(d / 2) as usize] / 255.0;
            let q = |h0: f64| {
                let mut c: f64 = ch(h0);
                if d % 2 == 1 {
                    c = 170.0 + c * 85.0 / 255.0;
                }
                // Kotlin roundToInt: yarımlar yukarı
                ((c * v + 0.5).floor() as i32).clamp(0, 255) as u32
            };
            (q(hue) << 16) | (q(hue - 120.0) << 8) | q(hue + 120.0)
        }
        _ => 0xFFFFFF,
    };
    (0xFF00_0000 | rgb) as i32
}

/// DXF 420 gerçek rengi → opak ARGB.
pub fn true_color(v: i32) -> i32 {
    (0xFF00_0000 | (v as u32 & 0xFF_FFFF)) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AutoCAD'in yayımlanmış tablosundan değerler.
    #[test]
    fn autocad_reference_colors() {
        for (i, rgb) in [
            (1, 0xFF0000),
            (5, 0x0000FF),
            (7, 0xFFFFFF),
            (10, 0xFF0000),
            (30, 0xFF7F00),
            (40, 0xFFBF00),
            (80, 0x3FFF00u32),
            (90, 0x00FF00),
            (170, 0x0000FF),
            (12, 0xBD0000),
        ] {
            let got = aci(i) as u32 & 0xFFFFFF;
            for s in [0, 8, 16] {
                let d = (got >> s & 255) as i32 - (rgb >> s & 255) as i32;
                assert!(d.abs() <= 1, "ACI {i}: {got:06X} ≠ {rgb:06X}");
            }
        }
        assert_eq!(aci(0), WHITE);
        assert_eq!(aci(300), WHITE);
    }
}
