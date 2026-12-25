//! Ulusal pafta bölümlemesi: 1/100 000'lik pafta 30' × 30'dır ve harfi ile sayısından adlanır (F21); 1/50 000 dörde (a–d),
//! 1/25 000 onun dörde (1–4), 1/10 000 ise 1/50 000'liğin yirmi beşe (1–25) bölünmesidir; 1/5 000 harf, 1/2 000 sayı, 1/1 000 harf,
//! 1/500 sayı ile dörde bölünür. Dörtte sıra kuzeybatıdan saat yönündedir, yirmi beşte kuzeybatıdan satır satır.

/// En küçük paftanın (1/500, 11,25″) derecedeki karşılığı.
const UNIT: f64 = 1.0 / 320.0;
/// Ölçek, kenarı ([`UNIT`]).
pub const SCALES: [(f64, i64); 8] =
    [(100_000.0, 160), (50_000.0, 80), (25_000.0, 40), (10_000.0, 16), (5_000.0, 8), (2_000.0, 4), (1_000.0, 2), (500.0, 1)];

/// Paftanın güneybatı köşesi ([`UNIT`]) ve ölçeği.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub lat: i64,
    pub lon: i64,
    pub size: i64,
}

fn quarter(lat: i64, lon: i64, half: i64) -> usize {
    match (lat.rem_euclid(2 * half) >= half, lon.rem_euclid(2 * half) >= half) {
        (true, false) => 0,
        (true, true) => 1,
        (false, true) => 2,
        (false, false) => 3,
    }
}

impl Cell {
    /// Noktanın bu ölçekteki paftası; bölümlemede olmayan ölçekte yok.
    pub fn at(lat: f64, lon: f64, scale: f64) -> Option<Cell> {
        let size = SCALES.iter().find(|s| s.0 == scale)?.1;
        let of = |v: f64| ((v / UNIT / size as f64 + 1e-9).floor() as i64) * size;
        (lat.is_finite() && lon.is_finite()).then(|| Cell { lat: of(lat), lon: of(lon), size })
    }
    /// Güney, batı, kuzey, doğu; derece.
    pub fn bounds(&self) -> [f64; 4] {
        [self.lat, self.lon, self.lat + self.size, self.lon + self.size].map(|v| v as f64 * UNIT)
    }
    pub fn scale(&self) -> f64 {
        SCALES.iter().find(|s| s.1 == self.size).map_or(0.0, |s| s.0)
    }
    /// Adı; Türkiye bölümlemesinin (36°–44° kuzey, 18° doğudan sonrası) dışında yok.
    pub fn name(&self) -> Option<String> {
        const ROWS: &[u8] = b"ABCDEFGHIJKLMNOP";
        // A satırının üst kenarı 44°
        let row = 44 * 320 / 160 - 1 - self.lat.div_euclid(160);
        let col = self.lon.div_euclid(160) - 36;
        let letter = *ROWS.get(usize::try_from(row).ok()?)? as char;
        if !(1..=99).contains(&col) {
            return None;
        }
        let mut s = format!("{letter}{col}");
        let (la, lo, n) = (self.lat, self.lon, self.size);
        let four = |half: i64, letters: bool| {
            let q = quarter(la, lo, half);
            if letters {
                char::from(b'a' + q as u8).to_string()
            } else {
                (q + 1).to_string()
            }
        };
        if n <= 80 {
            s += &format!("-{}", four(80, true));
        }
        if n == 40 {
            s += &four(40, false);
        }
        if n <= 16 {
            let (r, c) = (4 - la.rem_euclid(80) / 16, lo.rem_euclid(80) / 16);
            s += &format!("-{:02}", r * 5 + c + 1);
        }
        for (size, letters) in [(8, true), (4, false), (2, true), (1, false)] {
            if n <= size {
                s += &format!("-{}", four(size, letters));
            }
        }
        Some(s)
    }
    /// Kuzey, doğu, güney, batı komşusu.
    pub fn neighbors(&self) -> [Cell; 4] {
        let n = self.size;
        [(n, 0), (0, n), (-n, 0), (0, -n)].map(|(a, b)| Cell { lat: self.lat + a, lon: self.lon + b, size: n })
    }
}
/// Enlem ve boylam kutusuna değen paftalar, kuzeyden güneye.
pub fn cover([south, west, north, east]: [f64; 4], scale: f64, limit: usize) -> Option<Vec<Cell>> {
    let (a, b) = (Cell::at(south, west, scale)?, Cell::at(north, east, scale)?);
    let n = a.size;
    let (rows, cols) = ((b.lat - a.lat) / n + 1, (b.lon - a.lon) / n + 1);
    if rows.checked_mul(cols)? > limit as i64 {
        return None;
    }
    Some((0..rows).rev().flat_map(|r| (0..cols).map(move |c| Cell { lat: a.lat + r * n, lon: a.lon + c * n, size: n })).collect())
}
/// 40°30'00.000"
pub fn dms(v: f64) -> String {
    let total = (v.abs() * 3_600_000.0).round() as i64;
    let (d, m, s) = (total / 3_600_000, total / 60_000 % 60, total % 60_000);
    let rest = format!("{:03}", s % 1000);
    let rest = rest.trim_end_matches('0');
    let s = format!("{:02}{}{rest}", s / 1000, if rest.is_empty() { "" } else { "." });
    format!("{}{d}°{m:02}'{s}\"", if v < 0.0 { "-" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Yeri herkesçe bilinen 1/100 000'lik paftalar.
    #[test]
    fn known_sheets() {
        for (name, lat, lon) in [
            ("F21", 41.1, 28.9),
            ("G22", 40.98, 29.05),
            ("I29", 39.93, 32.86),
            ("L18", 38.42, 27.14),
            ("M28", 37.87, 32.48),
            ("O34", 36.99, 35.32),
        ] {
            assert_eq!(Cell::at(lat, lon, 100_000.0).unwrap().name().as_deref(), Some(name));
        }
    }
    /// Her pafta kendi üst ölçeğindekinin içindedir, adları tekildir ve alanı boşluksuz kaplar.
    #[test]
    fn nested_and_unique() {
        for (scale, count) in [(50_000.0, 4), (25_000.0, 16), (10_000.0, 100), (5_000.0, 400), (2_000.0, 1600), (1_000.0, 6400)] {
            let all = cover([41.0, 28.5, 41.4999, 28.9999], scale, 10_000).unwrap();
            assert_eq!(all.len(), count);
            let names: std::collections::BTreeSet<String> = all.iter().map(|c| c.name().unwrap()).collect();
            assert!(names.len() == count && names.iter().all(|n| n.starts_with("F21-")));
        }
        let c = Cell::at(41.499, 28.501, 1000.0).unwrap();
        assert_eq!(c.name().unwrap(), "F21-a-01-a-1-a");
        assert_eq!(c.neighbors()[0].name().unwrap(), "E21-d-21-d-4-d");
        assert_eq!(Cell::at(41.499, 28.501, 25_000.0).unwrap().name().unwrap(), "F21-a1");
        assert_eq!(Cell::at(41.001, 28.999, 500.0).unwrap().name().unwrap(), "F21-c-25-c-3-c-3");
        // köşe kendi paftasındadır; kenar kesin sayıdır
        assert_eq!(Cell::at(41.0, 28.5, 1000.0).unwrap().bounds()[..2], [41.0, 28.5]);
        assert_eq!(dms(41.49375), "41°29'37.5\"");
        assert_eq!(dms(41.5), "41°30'00\"");
        assert!(Cell::at(10.0, 28.0, 1000.0).unwrap().name().is_none());
    }
}
