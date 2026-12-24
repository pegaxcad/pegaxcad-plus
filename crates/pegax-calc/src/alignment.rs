//! Yatay güzergâh: some noktaları, her birinde klotoid–daire–klotoid. Geçiş eğrileri simetriktir.

use pegax_geom::math::{atan2, cos, hypot, sin, tan};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// Some noktası. Uç noktalarda yarıçap ve klotoid kullanılmaz.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pi {
    pub x: f64,
    pub y: f64,
    /// yarıçap; yoksa tasarım hızının asgarisi, 0: kurp konmaz
    pub r: Option<f64>,
    /// klotoid boyu; yoksa gerekiyorsa asgarisi, 0: klotoid yok
    pub ls: Option<f64>,
}

/// Güzergâhı kurulamaz kılan durum; `at` some noktasının (0'dan) sırası.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Problem {
    /// iki noktadan az ya da sıfır uzunluk
    TooShort,
    /// eksenin altında yüzey yok; kırmızı çizgi önerilemiyor
    NoGround,
    /// ardışık iki some noktası aynı yerde
    SamePoint { at: usize },
    /// güzergâh kendi üstüne dönüyor
    Reversal { at: usize },
    /// klotoidler sapma açısına sığmıyor
    SpiralTooLong { at: usize },
    /// kurplar `at` ile `at + 1` arasına sığmıyor; `missing` m eksik
    Overlap { at: usize, missing: f64 },
    /// kırmızı çizgide aynı yerde iki nokta
    SameStation { at: usize },
    /// düşey kurplar `at` ile `at + 1` arasına sığmıyor
    VerticalOverlap { at: usize, missing: f64 },
}

/// Kurp. İstasyonlar: `ts` klotoid başı, `sc` daire başı, `cs` daire sonu, `st` klotoid sonu.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Curve {
    /// some noktasının sırası
    pub at: usize,
    pub r: f64,
    pub ls: f64,
    /// sapma açısı, radyan (> 0)
    pub delta: f64,
    /// +1 sola, −1 sağa
    pub dir: f64,
    /// teğet boyu
    pub t: f64,
    /// bisektris (some noktasından kurp ortasına)
    pub external: f64,
    pub ts: f64,
    pub sc: f64,
    pub cs: f64,
    pub st: f64,
}

/// Güzergâhtaki yer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Station {
    pub p: [f64; 2],
    /// ilerleme doğrultusu (birim)
    pub u: [f64; 2],
    /// eğrilik, 1/m; sola +
    pub k: f64,
}

impl Station {
    /// Eksenden sağa `d` metre.
    pub fn aside(&self, d: f64) -> [f64; 2] {
        [self.p[0] + self.u[1] * d, self.p[1] - self.u[0] * d]
    }
}

/// Klotoidin başından `l` uzaklıkta yerel (boyuna, enine) koordinat. `a2 = R·Ls`.
pub fn clothoid(l: f64, a2: f64) -> [f64; 2] {
    let th = l * l / (2.0 * a2);
    // ∫cos, ∫sin (l²/2A²): terim oranlarıyla kuvvet serisi
    let (mut x, mut y, mut term, mut n) = (0.0, 0.0, l, 0u32);
    loop {
        let add = term / (2 * n + 1) as f64;
        let sign = if n % 4 < 2 { add } else { -add };
        if n % 2 == 0 {
            x += sign;
        } else {
            y += sign;
        }
        n += 1;
        term *= th / n as f64;
        if term.abs() <= 1e-18 * l.abs() || n > 200 {
            return [x, y];
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alignment {
    pub pis: Vec<[f64; 2]>,
    pub curves: Vec<Curve>,
    pub length: f64,
    /// aliymanların doğrultusu
    dirs: Vec<[f64; 2]>,
    /// aliyman some noktasına kadar uzatılsaydı oradaki istasyon
    tangent_start: Vec<f64>,
}

fn rotate(v: [f64; 2], a: f64) -> [f64; 2] {
    let (c, s) = (cos(a), sin(a));
    [v[0] * c - v[1] * s, v[0] * s + v[1] * c]
}
fn offset(p: [f64; 2], u: [f64; 2], along: f64, left: f64) -> [f64; 2] {
    [p[0] + u[0] * along - u[1] * left, p[1] + u[1] * along + u[0] * left]
}

/// Dairenin kayması ve klotoid ortası: (`p`, `k`).
fn shift(r: f64, ls: f64) -> [f64; 2] {
    if ls <= 0.0 {
        return [0.0, 0.0];
    }
    let ([x, y], th) = (clothoid(ls, r * ls), ls / (2.0 * r));
    [y - r * (1.0 - cos(th)), x - r * sin(th)]
}

impl Alignment {
    /// `auto_r`, `auto_ls(R)`: some noktasında verilmeyen yarıçap ve klotoid boyu.
    pub fn new(pis: &[Pi], auto_r: impl Fn() -> f64, auto_ls: impl Fn(f64) -> f64) -> Result<Alignment, Vec<Problem>> {
        let n = pis.len();
        if n < 2 {
            return Err(vec![Problem::TooShort]);
        }
        let mut problems = vec![];
        let (mut dirs, mut lens) = (vec![], vec![]);
        for (at, w) in pis.windows(2).enumerate() {
            let (dx, dy) = (w[1].x - w[0].x, w[1].y - w[0].y);
            let l = hypot(dx, dy);
            if l.is_nan() || l < 1e-3 {
                problems.push(Problem::SamePoint { at });
            }
            dirs.push([dx / l, dy / l]);
            lens.push(l);
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let mut curves: Vec<Curve> = vec![];
        let mut t = vec![0.0; n];
        for at in 1..n - 1 {
            let (a, b) = (dirs[at - 1], dirs[at]);
            let turn = atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]);
            let (delta, dir) = (turn.abs(), if turn >= 0.0 { 1.0 } else { -1.0 });
            let r = pis[at].r.unwrap_or_else(&auto_r);
            if delta < 1e-6 || r.is_nan() || r <= 0.0 {
                continue;
            }
            if delta > PI * 175.0 / 180.0 {
                problems.push(Problem::Reversal { at });
                continue;
            }
            let ls = pis[at].ls.unwrap_or_else(|| auto_ls(r)).max(0.0);
            if ls / r > delta + 1e-9 {
                problems.push(Problem::SpiralTooLong { at });
                continue;
            }
            let [p, k] = shift(r, ls);
            t[at] = (r + p) * tan(delta / 2.0) + k;
            let external = (r + p) / cos(delta / 2.0) - r;
            curves.push(Curve { at, r, ls, delta, dir, t: t[at], external, ts: 0.0, sc: 0.0, cs: 0.0, st: 0.0 });
        }
        for at in 0..n - 1 {
            let missing = t[at] + t[at + 1] - lens[at];
            if missing > 1e-6 {
                problems.push(Problem::Overlap { at, missing });
            }
        }
        if !problems.is_empty() {
            return Err(problems);
        }
        let (mut s, mut tangent_start) = (0.0, vec![]);
        let mut c = curves.iter_mut().peekable();
        for at in 0..n - 1 {
            tangent_start.push(s - t[at]);
            s += (lens[at] - t[at] - t[at + 1]).max(0.0);
            if let Some(c) = c.next_if(|c| c.at == at + 1) {
                c.ts = s;
                c.sc = s + c.ls;
                c.cs = c.sc + (c.r * c.delta - c.ls).max(0.0);
                c.st = c.cs + c.ls;
                s = c.st;
            }
        }
        Ok(Alignment { pis: pis.iter().map(|p| [p.x, p.y]).collect(), curves, length: s, dirs, tangent_start })
    }

    /// İstasyondaki yer; uçların dışında aliyman uzatılır.
    pub fn at(&self, s: f64) -> Station {
        let next = self.curves.partition_point(|c| c.ts <= s);
        if let Some(c) = next.checked_sub(1).map(|i| &self.curves[i]).filter(|c| s < c.st) {
            return self.on_curve(c, s);
        }
        // kurp dışında: kurpsuz kırılmalar da olabilir, son başlayan aliyman
        let first = next.checked_sub(1).map_or(0, |i| self.curves[i].at);
        let last = self.curves.get(next).map_or(self.dirs.len(), |c| c.at);
        let i = (first..last).rev().find(|i| self.tangent_start[*i] <= s).unwrap_or(first);
        let u = self.dirs[i];
        Station { p: offset(self.pis[i], u, s - self.tangent_start[i], 0.0), u, k: 0.0 }
    }

    fn on_curve(&self, c: &Curve, s: f64) -> Station {
        let (a, b, pi) = (self.dirs[c.at - 1], self.dirs[c.at], self.pis[c.at]);
        if s < c.sc {
            let (l, a2) = (s - c.ts, c.r * c.ls);
            let [x, y] = clothoid(l, a2);
            let p = offset(offset(pi, a, -c.t, 0.0), a, x, c.dir * y);
            return Station { p, u: rotate(a, c.dir * l * l / (2.0 * a2)), k: c.dir * l / a2 };
        }
        if s > c.cs {
            // çıkış klotoidi sondan geriye
            let (l, a2) = (c.st - s, c.r * c.ls);
            let [x, y] = clothoid(l, a2);
            let p = offset(offset(pi, b, c.t, 0.0), b, -x, c.dir * y);
            return Station { p, u: rotate(b, -c.dir * l * l / (2.0 * a2)), k: c.dir * l / a2 };
        }
        let th = c.ls / (2.0 * c.r) + (s - c.sc) / c.r;
        let [p, k] = shift(c.r, c.ls);
        let start = offset(pi, a, -c.t, 0.0);
        Station { p: offset(start, a, k + c.r * sin(th), c.dir * (p + c.r * (1.0 - cos(th)))), u: rotate(a, c.dir * th), k: c.dir / c.r }
    }

    /// Ana noktalar: baş, son, kurp ve klotoid uçları, kırılmalar; sıralı.
    pub fn main_points(&self) -> Vec<f64> {
        let mut v = vec![0.0, self.length];
        v.extend(self.curves.iter().flat_map(|c| [c.ts, c.sc, c.cs, c.st]));
        let curved = |i: usize| self.curves.iter().any(|c| c.at == i);
        v.extend((1..self.dirs.len()).filter(|i| !curved(*i)).map(|i| self.tangent_start[i]));
        v.sort_by(f64::total_cmp);
        v.dedup_by(|a, b| *a - *b < 1e-6);
        v
    }

    /// Çizim noktaları: kirişin yaydan sapması en çok `tol`.
    pub fn stations(&self, tol: f64) -> Vec<f64> {
        let main = self.main_points();
        let mut out = vec![main[0]];
        for w in main.windows(2) {
            let r = self.curves.iter().find(|c| w[0] >= c.ts - 1e-6 && w[1] <= c.st + 1e-6).map(|c| c.r);
            let parts = r.map_or(1.0, |r| ((w[1] - w[0]) / (8.0 * r * tol).sqrt()).ceil().clamp(1.0, 10_000.0));
            out.extend((1..=parts as usize).map(|i| w[0] + (w[1] - w[0]) * i as f64 / parts));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(p: &[(f64, f64, f64, f64)]) -> Result<Alignment, Vec<Problem>> {
        let pis: Vec<Pi> = p.iter().map(|p| Pi { x: p.0, y: p.1, r: Some(p.2), ls: Some(p.3) }).collect();
        Alignment::new(&pis, || unreachable!(), |_| unreachable!())
    }

    /// Yayımlanmış Fresnel değerleri: C(1) = 0,7798934004, S(1) = 0,4382591474; C(2) = 0,4882534061, S(2) = 0,3434156784.
    #[test]
    fn clothoid_is_the_fresnel_integral() {
        for (l, c, s) in [(1.0, 0.779_893_400_376_822_8, 0.438_259_147_390_354_8), (2.0, 0.488_253_406_075_340_8, 0.343_415_678_363_698_2)]
        {
            let [x, y] = clothoid(l, 1.0 / PI);
            assert!((x - c).abs() < 1e-13 && (y - s).abs() < 1e-13, "{x} {y}");
        }
    }

    /// Elle: Δ = 90°, R = 100 → T = 100, yay 157,08, bisektris 41,42.
    #[test]
    fn simple_curve_by_hand() {
        let a = build(&[(0.0, 0.0, 0.0, 0.0), (300.0, 0.0, 100.0, 0.0), (300.0, 300.0, 0.0, 0.0)]).unwrap();
        let c = a.curves[0];
        assert!(
            (c.t - 100.0).abs() < 1e-9 && (c.st - c.ts - 50.0 * PI).abs() < 1e-9 && (c.external - 100.0 * (2f64.sqrt() - 1.0)).abs() < 1e-9
        );
        assert!((a.length - (400.0 + 50.0 * PI)).abs() < 1e-9 && c.dir == 1.0);
        let mid = a.at((c.ts + c.st) / 2.0);
        let q = 100.0 * (1.0 - 0.5f64.sqrt());
        assert!((mid.p[0] - 300.0 + q).abs() < 1e-9 && (mid.p[1] - q).abs() < 1e-9);
        // bisektris yönünde: some noktasının dışında, eksenlere eşit uzaklıkta
        let out = mid.aside(100.0);
        assert!((out[0] - 200.0 - 100.0 * 2f64.sqrt()).abs() < 1e-9 && (out[1] - 100.0 + 100.0 * 2f64.sqrt()).abs() < 1e-9);
    }

    /// Eğriliğin sayısal integrali konumu ve doğrultuyu verir (kapalı formüllerden bağımsız); klotoidli, ters ve kırık güzergâh.
    #[test]
    fn position_is_the_integral_of_curvature() {
        let a = build(&[
            (1000.0, 2000.0, 0.0, 0.0),
            (1400.0, 2100.0, 250.0, 60.0),
            (1700.0, 1800.0, 180.0, 45.0),
            (2100.0, 1900.0, 0.0, 0.0),
            (2400.0, 1850.0, 400.0, 0.0),
            (2700.0, 2050.0, 0.0, 0.0),
        ])
        .unwrap();
        assert_eq!(a.curves.len(), 3);
        for w in a.main_points().windows(2) {
            let n = 2000;
            let h = (w[1] - w[0]) / n as f64;
            let start = a.at(w[0] + 1e-9);
            let mut p = start.p;
            let mut th = atan2(start.u[1], start.u[0]);
            // orta nokta kuralı
            for i in 0..n {
                let s = w[0] + (i as f64 + 0.5) * h;
                let k = a.at(s).k;
                let mid = th + k * h / 2.0;
                p = [p[0] + h * cos(mid), p[1] + h * sin(mid)];
                th += k * h;
            }
            let end = a.at(w[1] - 1e-9);
            assert!(hypot(p[0] - end.p[0], p[1] - end.p[1]) < 1e-5, "{w:?}: {p:?} {end:?}");
            assert!((cos(th) - end.u[0]).abs() < 1e-7 && (sin(th) - end.u[1]).abs() < 1e-7);
        }
        // konum süreklidir; doğrultu yalnız kırılmada değişir
        for s in a.main_points() {
            let (l, r) = (a.at(s - 1e-7), a.at(s + 1e-7));
            assert!(hypot(l.p[0] - r.p[0], l.p[1] - r.p[1]) < 1e-6);
        }
        let end = a.at(a.length);
        assert!(hypot(end.p[0] - 2700.0, end.p[1] - 2050.0) < 1e-9);
    }

    #[test]
    fn impossible_alignments_say_why() {
        let p = |r: f64, ls: f64| build(&[(0.0, 0.0, 0.0, 0.0), (100.0, 0.0, r, ls), (100.0, 100.0, 0.0, 0.0)]).unwrap_err();
        assert!(matches!(p(150.0, 0.0)[0], Problem::Overlap { at: 0, missing } if (missing - 50.0).abs() < 1e-9));
        assert_eq!(p(20.0, 40.0), [Problem::SpiralTooLong { at: 1 }]);
        assert_eq!(build(&[(0.0, 0.0, 0.0, 0.0)]).unwrap_err(), [Problem::TooShort]);
        assert_eq!(build(&[(0.0, 0.0, 0.0, 0.0), (0.0, 0.0, 0.0, 0.0)]).unwrap_err(), [Problem::SamePoint { at: 0 }]);
        assert_eq!(
            build(&[(0.0, 0.0, 0.0, 0.0), (100.0, 0.0, 10.0, 0.0), (0.0, 1.0, 0.0, 0.0)]).unwrap_err(),
            [Problem::Reversal { at: 1 }]
        );
    }
}
