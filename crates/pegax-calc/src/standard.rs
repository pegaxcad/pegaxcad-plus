//! KGM Karayolu Tasarım El Kitabı (2022) tasarım değerleri. Şartname: `kaynak/kotlin/RoadStd.kt`; tablolar ondan
//! üretildi, hakemle bit bit karşılaştırılır (`pegax-diff --yol`). Hız tabloları 20…120 km/sa, arada doğrusal.

use pegax_geom::math::{cos, to_radians};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

const NAN: f64 = f64::NAN;
type Table = [f64; 11];

/// Tablo 3-1: asgari duruş görüş mesafesi (m)
pub const DGM: Table = [20.0, 30.0, 45.0, 60.0, 75.0, 95.0, 120.0, 145.0, 170.0, 200.0, 235.0];
/// Tablo 3-2: asgari geçiş görüş mesafesi (m)
pub const GGM: Table = [NAN, 120.0, 140.0, 160.0, 180.0, 210.0, 245.0, 280.0, 320.0, 355.0, NAN];
/// Tablo 3-5: azami yanal sürtünme faktörü
pub const FMAX: Table = [0.35, 0.28, 0.23, 0.19, 0.17, 0.15, 0.14, 0.13, 0.12, 0.11, 0.09];
/// Tablo 3-5: asgari kurp yarıçapı (m), azami dever %4
pub const RMIN4: Table = [10.0, 25.0, 50.0, 90.0, 135.0, 205.0, 280.0, 380.0, 495.0, NAN, NAN];
/// %6
pub const RMIN6: Table = [10.0, 25.0, 45.0, 80.0, 125.0, 185.0, 255.0, 340.0, 440.0, 565.0, 760.0];
/// %8
pub const RMIN8: Table = [10.0, 20.0, 45.0, 75.0, 115.0, 170.0, 230.0, 305.0, 395.0, 505.0, 670.0];
/// Tablo 3-6: asgari kurp uzunluğu (m)
pub const LMIN_CURVE: Table = [15.0, 20.0, 25.0, 30.0, 35.0, 40.0, 45.0, 50.0, 55.0, 60.0, 65.0];
/// Tablo 3-9: geçiş eğrisi kullanımı için azami yarıçap (m)
pub const RMAX_SPIRAL: Table = [24.0, 54.0, 95.0, 148.0, 213.0, 290.0, 379.0, 480.0, 592.0, 716.0, 852.0];
/// Tablo 3-10: azami göreceli eğim (%)
pub const DELTA_G: Table = [0.80, 0.75, 0.70, 0.65, 0.60, 0.55, 0.50, 0.47, 0.44, 0.41, 0.38];
/// Tablo 3-18: düşey kurp katsayısı K, tepe (duruş görüşü)
pub const K_CREST: Table = [1.0, 2.0, 5.0, 9.0, 13.0, 21.0, 33.0, 48.0, 66.0, 91.0, 125.0];
/// dere
pub const K_SAG: Table = [3.0, 4.0, 8.0, 11.0, 15.0, 20.0, 27.0, 34.0, 41.0, 49.0, 59.0];
/// tepe (geçiş görüşü)
pub const K_CREST_GGM: Table = [NAN, 17.0, 23.0, 30.0, 38.0, 52.0, 70.0, 91.0, 119.0, 146.0, NAN];
/// ortalama seyir hızı (dever dağılımı, AASHTO Yöntem 5)
pub const V_RUN: Table = [20.0, 30.0, 40.0, 47.0, 55.0, 63.0, 70.0, 77.0, 85.0, 91.0, 98.0];

/// Genişletme tablolarının yarıçap satırları (m)
const WR: [f64; 23] = [
    3000.0, 2500.0, 2000.0, 1500.0, 1000.0, 900.0, 800.0, 700.0, 600.0, 500.0, 400.0, 300.0, 250.0, 200.0, 150.0, 140.0, 130.0, 120.0,
    110.0, 100.0, 90.0, 80.0, 70.0,
];
/// Tablo 3-7 (WB-19): kaplama 7,2 / 6,6 / 6,0 m; satır yarıçap, sütun 50…100 km/sa
const W72: [[f64; 6]; 23] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.1],
    [0.0, 0.0, 0.0, 0.1, 0.1, 0.1],
    [0.0, 0.1, 0.1, 0.1, 0.1, 0.2],
    [0.1, 0.2, 0.2, 0.2, 0.3, 0.3],
    [0.2, 0.2, 0.2, 0.3, 0.3, 0.3],
    [0.2, 0.2, 0.3, 0.3, 0.3, 0.4],
    [0.3, 0.3, 0.3, 0.4, 0.4, 0.4],
    [0.3, 0.4, 0.4, 0.4, 0.5, 0.5],
    [0.4, 0.4, 0.5, 0.5, 0.6, 0.6],
    [0.5, 0.6, 0.6, 0.7, 0.7, 0.8],
    [0.7, 0.8, 0.8, 0.9, 1.0, 1.0],
    [0.9, 1.0, 1.0, 1.1, 1.1, NAN],
    [1.1, 1.2, 1.3, 1.3, NAN, NAN],
    [1.5, 1.6, 1.7, 1.8, NAN, NAN],
    [1.6, 1.7, NAN, NAN, NAN, NAN],
    [1.8, 1.8, NAN, NAN, NAN, NAN],
    [1.9, 2.0, NAN, NAN, NAN, NAN],
    [2.1, 2.2, NAN, NAN, NAN, NAN],
    [2.3, 2.4, NAN, NAN, NAN, NAN],
    [2.5, NAN, NAN, NAN, NAN, NAN],
    [2.8, NAN, NAN, NAN, NAN, NAN],
    [3.2, NAN, NAN, NAN, NAN, NAN],
];
const W66: [[f64; 6]; 23] = [
    [0.2, 0.3, 0.3, 0.3, 0.3, 0.3],
    [0.3, 0.3, 0.3, 0.3, 0.3, 0.4],
    [0.3, 0.3, 0.3, 0.4, 0.4, 0.4],
    [0.3, 0.4, 0.4, 0.4, 0.4, 0.5],
    [0.4, 0.5, 0.5, 0.5, 0.6, 0.6],
    [0.5, 0.5, 0.5, 0.6, 0.6, 0.6],
    [0.5, 0.5, 0.6, 0.6, 0.6, 0.7],
    [0.6, 0.6, 0.6, 0.7, 0.7, 0.7],
    [0.6, 0.7, 0.7, 0.7, 0.8, 0.8],
    [0.7, 0.7, 0.8, 0.8, 0.9, 0.9],
    [0.8, 0.9, 0.9, 1.0, 1.0, 1.1],
    [1.0, 1.1, 1.1, 1.2, 1.3, 1.3],
    [1.2, 1.3, 1.3, 1.4, 1.4, NAN],
    [1.4, 1.5, 1.6, 1.6, NAN, NAN],
    [1.8, 1.9, 2.0, 2.1, NAN, NAN],
    [1.9, 2.0, NAN, NAN, NAN, NAN],
    [2.1, 2.1, NAN, NAN, NAN, NAN],
    [2.2, 2.3, NAN, NAN, NAN, NAN],
    [2.4, 2.5, NAN, NAN, NAN, NAN],
    [2.6, 2.7, NAN, NAN, NAN, NAN],
    [2.8, NAN, NAN, NAN, NAN, NAN],
    [3.1, NAN, NAN, NAN, NAN, NAN],
    [3.5, NAN, NAN, NAN, NAN, NAN],
];
const W60: [[f64; 6]; 23] = [
    [0.5, 0.6, 0.6, 0.6, 0.6, 0.6],
    [0.6, 0.6, 0.6, 0.6, 0.6, 0.7],
    [0.6, 0.6, 0.6, 0.7, 0.7, 0.7],
    [0.6, 0.7, 0.7, 0.7, 0.7, 0.8],
    [0.7, 0.8, 0.8, 0.8, 0.9, 0.9],
    [0.8, 0.8, 0.8, 0.9, 0.9, 0.9],
    [0.8, 0.8, 0.9, 0.9, 0.9, 1.0],
    [0.9, 0.9, 0.9, 1.0, 1.0, 1.0],
    [0.9, 1.0, 1.0, 1.0, 1.1, 1.1],
    [1.0, 1.0, 1.1, 1.1, 1.2, 1.2],
    [1.1, 1.2, 1.2, 1.3, 1.3, 1.4],
    [1.3, 1.4, 1.4, 1.5, 1.6, 1.6],
    [1.5, 1.6, 1.6, 1.7, 1.7, NAN],
    [1.7, 1.8, 1.9, 1.9, NAN, NAN],
    [2.1, 2.2, 2.3, 2.4, NAN, NAN],
    [2.2, 2.3, NAN, NAN, NAN, NAN],
    [2.4, 2.4, NAN, NAN, NAN, NAN],
    [2.5, 2.6, NAN, NAN, NAN, NAN],
    [2.7, 2.8, NAN, NAN, NAN, NAN],
    [2.9, 3.0, NAN, NAN, NAN, NAN],
    [3.1, NAN, NAN, NAN, NAN, NAN],
    [3.4, NAN, NAN, NAN, NAN, NAN],
    [3.8, NAN, NAN, NAN, NAN, NAN],
];
/// Tablo 3-8: düzeltme; SU-9, WB-12, WB-20D, WB-33D
const WCORR: [[f64; 4]; 23] = [
    [-0.4, -0.3, 0.0, 0.0],
    [-0.4, -0.3, 0.0, 0.1],
    [-0.4, -0.4, 0.0, 0.1],
    [-0.4, -0.4, -0.1, 0.1],
    [-0.5, -0.4, -0.1, 0.1],
    [-0.5, -0.4, -0.1, 0.1],
    [-0.5, -0.4, -0.1, 0.2],
    [-0.5, -0.5, -0.1, 0.2],
    [-0.6, -0.5, -0.1, 0.2],
    [-0.6, -0.5, -0.2, 0.3],
    [-0.7, -0.6, -0.2, 0.3],
    [-0.8, -0.7, -0.3, 0.4],
    [-0.9, -0.8, -0.3, 0.5],
    [-1.1, -0.9, -0.4, 0.6],
    [-1.3, -1.1, -0.6, 0.8],
    [-1.4, -1.2, -0.6, 0.9],
    [-1.5, -1.2, -0.6, 1.0],
    [-1.6, -1.3, -0.7, 1.1],
    [-1.7, -1.4, -0.8, 1.2],
    [-1.8, -1.5, -0.8, 1.3],
    [-2.0, -1.6, -0.9, 1.4],
    [-2.2, -1.8, -1.0, 1.6],
    [-2.5, -2.0, -1.2, 1.9],
];

/// Hız tablosundan değer.
pub fn at(table: &Table, v: f64) -> f64 {
    let x = (v - 20.0) / 10.0;
    if x <= 0.0 {
        return table[0];
    }
    if x >= (table.len() - 1) as f64 {
        return table[table.len() - 1];
    }
    let i = x as usize;
    let (f, a, b) = (x - i as f64, table[i], table[i + 1]);
    match (a.is_nan(), b.is_nan()) {
        (true, _) => b,
        (_, true) => a,
        _ => a + (b - a) * f,
    }
}

/// Tablo 3-5: asgari yarıçap (m); tablo dışında Denklem 3-4.
pub fn rmin(v: f64, emax: f64) -> f64 {
    let t = if emax <= 4.5 {
        &RMIN4
    } else if emax <= 7.0 {
        &RMIN6
    } else {
        &RMIN8
    };
    let r = at(t, v);
    if r.is_nan() {
        v * v / (127.0 * (emax / 100.0 + at(&FMAX, v)))
    } else {
        r
    }
}

/// Denklem 3-1: duruş görüş mesafesi (m); `g` boyuna eğim (ondalık, + çıkış).
pub fn dgm(v: f64, g: f64) -> f64 {
    let g = g.clamp(-0.15, 0.15);
    let calc = 0.278 * v * 2.0 + v * v / (254.0 * (3.4 / 9.81 + g));
    let design = at(&DGM, v);
    if g < -0.03 {
        design.max(calc)
    } else {
        design
    }
}

/// Denklem 3-18 ve 3-19: asgari geçiş eğrisi boyu (m).
pub fn ls_min(v: f64, r: f64) -> f64 {
    (24.0 * 0.2 * r).sqrt().max(0.0214 * v * v * v / (r * 1.2))
}
/// Denklem 3-20: azami geçiş eğrisi boyu (m).
pub fn ls_max(r: f64) -> f64 {
    (24.0 * 1.0 * r).sqrt()
}
/// Denklem 3-5: kurpta yanal görüş açıklığı (m).
pub fn lateral_clearance(r: f64, s: f64) -> f64 {
    r * (1.0 - cos(to_radians(28.65 * s / r)))
}

/// Dever durumu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Super {
    /// normal çatı eğimi korunur
    Crown,
    /// ters eğim kaldırılır; dever = çatı eğimi
    Removed,
    Full,
}

/// Dever (%): Tablo 3-12…3-14'ün dayandığı AASHTO Yöntem 5. `en`: çatı eğimi (%).
pub fn superelevation(v: f64, r: f64, emax_pct: f64, en: f64) -> (f64, Super) {
    let emax = emax_pct / 100.0;
    let fmax = at(&FMAX, v);
    let rmin = v * v / (127.0 * (emax + fmax));
    if r <= rmin {
        return (emax_pct, Super::Full);
    }
    let vr = at(&V_RUN, v);
    let rpi = vr * vr / (127.0 * emax);
    let h = emax * v * v / (vr * vr) - emax;
    let ta1 = h * rpi;
    let (i_rmin, i_rpi, i_r) = (1.0 / rmin, 1.0 / rpi, 1.0 / r);
    let ta2 = (fmax - h) / (i_rmin - i_rpi);
    let m0 = i_rpi * (i_rmin - i_rpi) * (ta2 - ta1) / (2.0 * i_rmin);
    let f = if i_r <= i_rpi {
        m0 * (i_r / i_rpi) * (i_r / i_rpi) + i_r * ta1
    } else {
        let q = (i_rmin - i_r) / (i_rmin - i_rpi);
        m0 * (q * q) + h + (i_r - i_rpi) * ta2
    };
    let e = (v * v / (127.0 * r) - f) * 100.0;
    if e < en * 0.7 {
        (en, Super::Crown)
    } else if e < en {
        (en, Super::Removed)
    } else {
        (e.min(emax_pct), Super::Full)
    }
}

/// Tablo 3-11: döndürülen şerit sayısı düzeltmesi.
fn bw(n: f64) -> f64 {
    [(1.0, 1.0), (1.5, 0.83), (2.0, 0.75), (2.5, 0.70), (3.0, 0.67)].iter().find(|b| n <= b.0).map_or(0.64, |b| b.1)
}
/// Denklem 3-22: dever rakortmanı (m).
pub fn lr(v: f64, e: f64, lanes: f64, lane: f64) -> f64 {
    lane * lanes * e * bw(lanes) / at(&DELTA_G, v)
}
/// Denklem 3-23: çatı eğiminden sıfıra geçiş (m).
pub fn lt(lr: f64, e: f64, en: f64) -> f64 {
    if e <= 0.0 {
        0.0
    } else {
        en / e * lr
    }
}
/// Tablo 3-15: rakortmanın aliymanda kalan oranı.
pub fn lr_on_tangent(v: f64, lanes: f64) -> f64 {
    let (lo, hi) =
        [(1.0, (0.80, 0.70)), (1.5, (0.85, 0.75)), (2.5, (0.90, 0.80))].iter().find(|b| lanes <= b.0).map_or((0.90, 0.85), |b| b.1);
    if v <= 70.0 {
        lo
    } else {
        hi
    }
}

/// Kurp genişletmesinde kullanılan tasarım taşıtları (Tablo 2-4).
pub const VEHICLES: [&str; 5] = ["WB-12", "WB-19", "SU-9", "WB-20D", "WB-33D"];

/// Kurp genişletmesi (m; Tablo 3-7 ve 3-8). R < 70 m için NaN (Bölüm 5.2.7.1).
pub fn widening(r: f64, v: f64, pavement: f64, vehicle: &str, lanes: u32) -> f64 {
    if r < 70.0 {
        return NAN;
    }
    if r > 3000.0 {
        return 0.0;
    }
    let row = |tab: &[[f64; 6]; 23], i: usize| {
        let x = (v.clamp(50.0, 100.0) - 50.0) / 10.0;
        let (a, j) = (&tab[i], (x as usize).min(4));
        let f = x - j as f64;
        let p = a[..=j].iter().rev().find(|p| !p.is_nan()).copied().unwrap_or(NAN);
        let q = if a[j + 1].is_nan() { p } else { a[j + 1] };
        p + (q - p) * f
    };
    let mut i = 0;
    while i + 1 < WR.len() && WR[i + 1] >= r {
        i += 1;
    }
    let last = i + 1 >= WR.len();
    let val = |tab: &[[f64; 6]; 23]| {
        if last {
            return row(tab, i);
        }
        row(tab, i) + (row(tab, i + 1) - row(tab, i)) * ((WR[i] - r) / (WR[i] - WR[i + 1]))
    };
    let w = if pavement >= 7.2 {
        val(&W72)
    } else if pavement >= 6.6 {
        val(&W66) + (val(&W72) - val(&W66)) * (pavement - 6.6) / 0.6
    } else if pavement >= 6.0 {
        val(&W60) + (val(&W66) - val(&W60)) * (pavement - 6.0) / 0.6
    } else {
        val(&W60) + (6.0 - pavement) / 2.0
    };
    let corr = match ["SU-9", "WB-12", "WB-20D", "WB-33D"].iter().position(|n| *n == vehicle) {
        None => 0.0,
        Some(c) if last => WCORR[i][c],
        Some(c) => WCORR[i][c] + (WCORR[i + 1][c] - WCORR[i][c]) * (WR[i] - r) / (WR[i] - WR[i + 1]),
    };
    let k = match lanes {
        0..=2 => 1.0,
        3 => 1.5,
        _ => 2.0,
    };
    ((w + corr) * k).max(0.0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Topo {
    Flat,
    #[default]
    Rolling,
    Mountain,
}

/// Yol sınıfı (Tablo 2-3, 3-16, 4-1); diziler düz, dalgalı, dağlık. Uzunluklar m, eğimler %.
#[derive(Debug, PartialEq)]
pub struct RoadClass {
    pub id: &'static str,
    pub divided: bool,
    pub emax: f64,
    /// yüksek ve düşük tasarım hızı, km/sa
    pub speeds: [[f64; 2]; 3],
    pub max_grade: [f64; 3],
    pub lane: [f64; 3],
    pub shoulder: [f64; 3],
    /// platform genişliği; kent içinde NaN
    pub platform: [f64; 3],
}

#[rustfmt::skip]
pub const CLASSES: [RoadClass; 9] = [
    RoadClass { id: "B", divided: true, emax: 8.0, speeds: [[110.0, 90.0], [100.0, 80.0], [80.0, 60.0]], max_grade: [4.0, 5.0, 6.0], lane: [3.5, 3.5, 3.5], shoulder: [2.5, 2.5, 2.5], platform: [25.0, 25.0, 25.0] },
    RoadClass { id: "1", divided: false, emax: 8.0, speeds: [[100.0, 80.0], [80.0, 70.0], [70.0, 60.0]], max_grade: [4.0, 6.0, 7.0], lane: [3.5, 3.5, 3.5], shoulder: [2.5, 2.5, 2.5], platform: [12.0, 12.0, 12.0] },
    RoadClass { id: "2", divided: false, emax: 8.0, speeds: [[80.0, 70.0], [70.0, 60.0], [60.0, 40.0]], max_grade: [5.0, 7.0, 8.0], lane: [3.5, 3.5, 3.5], shoulder: [1.5, 1.5, 1.5], platform: [10.0, 10.0, 10.0] },
    RoadClass { id: "3", divided: false, emax: 8.0, speeds: [[70.0, 60.0], [60.0, 50.0], [50.0, 30.0]], max_grade: [6.0, 8.0, 12.0], lane: [3.0, 3.0, 3.0], shoulder: [1.0, 1.0, 1.0], platform: [8.0, 8.0, 8.0] },
    RoadClass { id: "4", divided: false, emax: 8.0, speeds: [[50.0, 40.0], [40.0, 30.0], [30.0, 20.0]], max_grade: [6.0, 12.0, 16.0], lane: [3.0, 2.75, 2.5], shoulder: [0.5, 0.5, 0.5], platform: [7.0, 6.5, 6.0] },
    RoadClass { id: "CB", divided: true, emax: 8.0, speeds: [[110.0, 80.0], [90.0, 70.0], [80.0, 60.0]], max_grade: [4.0, 5.0, 6.0], lane: [3.5, 3.5, 3.5], shoulder: [2.5, 2.5, 2.5], platform: [25.0, 25.0, 25.0] },
    RoadClass { id: "CI", divided: false, emax: 8.0, speeds: [[90.0, 60.0], [80.0, 60.0], [60.0, 50.0]], max_grade: [4.0, 6.0, 7.0], lane: [3.5, 3.5, 3.5], shoulder: [2.5, 2.5, 2.5], platform: [12.0, 12.0, 12.0] },
    RoadClass { id: "KB", divided: true, emax: 4.0, speeds: [[80.0, 60.0], [70.0, 50.0], [60.0, 40.0]], max_grade: [4.0, 5.0, 6.0], lane: [3.25, 3.25, 3.25], shoulder: [1.0, 1.0, 1.0], platform: [NAN, NAN, NAN] },
    RoadClass { id: "KI", divided: false, emax: 4.0, speeds: [[70.0, 50.0], [60.0, 30.0], [60.0, 30.0]], max_grade: [4.0, 6.0, 7.0], lane: [3.5, 3.5, 3.5], shoulder: [1.0, 1.0, 1.0], platform: [NAN, NAN, NAN] },
];

/// Bilinmeyen sınıfta 1. sınıf iki yönlü yol.
pub fn class(id: &str) -> &'static RoadClass {
    CLASSES.iter().find(|c| c.id == id).unwrap_or(&CLASSES[1])
}

/// Yarıçaptan (m) ve yaydan sapma açısı, derece.
pub(crate) fn degrees(rad: f64) -> f64 {
    rad * 180.0 / PI
}

#[cfg(test)]
mod tests {
    use super::*;

    /// El Kitabı'nın tablo değerleri (Tablo 3-14).
    #[test]
    fn superelevation_matches_the_handbook() {
        assert!((superelevation(60.0, 200.0, 8.0, 2.0).0 - 6.82).abs() < 0.05);
        assert!((superelevation(100.0, 1000.0, 8.0, 2.0).0 - 4.80).abs() < 0.05);
        assert_eq!(superelevation(60.0, 100.0, 8.0, 2.0), (8.0, Super::Full));
        assert_eq!(superelevation(60.0, 5000.0, 8.0, 2.0), (2.0, Super::Crown));
    }

    /// Hesaplanan duruş görüş mesafesi tablo değerini aşmaz, ona yakındır.
    #[test]
    fn tables_agree_with_their_equations() {
        for (i, d) in DGM.iter().enumerate() {
            let v = 20.0 + 10.0 * i as f64;
            let calc = 0.278 * v * 2.0 + v * v / (254.0 * 3.4 / 9.81);
            assert!(calc <= d + 5.0 && calc > d - 10.0, "{v}: {calc} {d}");
        }
        for (i, r) in RMIN8.iter().enumerate() {
            let v = 20.0 + 10.0 * i as f64;
            let calc = v * v / (127.0 * (0.08 + FMAX[i]));
            assert!((calc - r).abs() < 6.0, "{v}: {calc} {r}");
        }
    }
}
