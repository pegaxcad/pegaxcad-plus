//! Netcad renk numarası ↔ AutoCAD renk numarası (ACI).

use pegax_model::color as palette;

/// Netcad'in DXF aktarımından gözlenen eşlemeler; listede olmayan numara kendisidir.
#[rustfmt::skip]
const PAIRS: [(u8, u8); 54] = [
    (1, 5), (2, 3), (3, 4), (4, 1), (5, 30), (6, 56), (7, 40), (8, 9),
    (9, 150), (10, 6), (11, 91), (12, 171), (13, 11), (14, 2), (15, 7), (16, 18),
    (17, 172), (19, 132), (23, 52), (24, 15), (25, 152), (26, 212), (28, 173), (48, 253),
    (50, 94), (160, 253), (232, 143), (35, 132), (42, 212), (43, 93), (45, 13), (66, 96),
    (75, 97), (80, 7), (81, 178), (84, 18), (110, 2), (121, 157), (122, 232), (130, 126),
    (142, 51), (153, 163), (156, 143), (164, 31), (170, 233), (180, 254), (184, 9), (186, 223),
    (201, 233), (206, 207), (216, 33), (220, 43), (237, 8), (251, 151),
];

/// Netcad renk no → ACI; 0 tabakanın rengidir.
pub fn aci(no: i32, layer: bool) -> i32 {
    match PAIRS.iter().find(|p| p.0 as i32 == no) {
        Some(p) => p.1 as i32,
        None if no == 0 => {
            if layer {
                7
            } else {
                256
            }
        }
        None => no.clamp(1, 255),
    }
}

/// ARGB rengi en iyi gösteren Netcad numarası (1–255; kareli RGB uzaklığı, eşitlikte küçük numara).
pub fn nearest(argb: i32) -> u8 {
    let rgb = |c: i32| [c >> 16 & 255, c >> 8 & 255, c & 255];
    let a = rgb(argb);
    let dist = |n: &u8| rgb(palette::aci(aci(*n as i32, true))).iter().zip(a).map(|(x, y)| (x - y) * (x - y)).sum::<i32>();
    (1..=255).min_by_key(dist).unwrap_or(15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_survive_a_round_trip() {
        // (ACI, Netcad): kırmızı, sarı, yeşil, camgöbeği, mavi, mor, beyaz
        for (c, n) in [(1, 4), (2, 14), (3, 2), (4, 3), (5, 1), (6, 10), (7, 15)] {
            assert_eq!((nearest(palette::aci(c)), aci(n as i32, false)), (n, c));
        }
        // her Netcad rengi kendisi gibi görünen bir numaraya döner
        for n in 1..=255 {
            let c = palette::aci(aci(n, false));
            assert_eq!(palette::aci(aci(nearest(c) as i32, false)), c);
        }
        assert_eq!((aci(0, true), aci(0, false), aci(999, true)), (7, 256, 255));
    }
}
