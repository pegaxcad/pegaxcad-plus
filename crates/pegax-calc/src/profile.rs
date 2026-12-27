//! Kırmızı çizgi: düşey some noktaları, aralarında sabit eğim, her birinde simetrik parabol.

use crate::alignment::{Problem, FIT};
use serde::{Deserialize, Serialize};

/// Düşey some noktası.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pvi {
    /// istasyon
    pub s: f64,
    pub z: f64,
    /// düşey kurp boyu; yoksa önerilen, 0: kurp yok
    pub l: Option<f64>,
    /// kurp boyu yerine K (m/%); `l` verilmişse kullanılmaz
    #[serde(skip_serializing_if = "Option::is_none")]
    pub k: Option<f64>,
    /// bu noktadan sonraki kolun kilitli eğimi, %
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grade: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    /// istasyona göre sıralı; `l` hep dolu
    pub pvis: Vec<Pvi>,
}

impl Profile {
    /// `auto(g1, g2)`: verilmeyen kurp boyu. Önerilen boylar komşu kurplara sığacak kadar kısaltılır.
    pub fn new(pvis: &[Pvi], auto: impl Fn(f64, f64) -> f64) -> Result<Profile, Vec<Problem>> {
        let mut p: Vec<Pvi> = pvis.to_vec();
        p.sort_by(|a, b| a.s.total_cmp(&b.s));
        let n = p.len();
        let same = p.windows(2).position(|w| w[1].s - w[0].s < 1e-3);
        if let Some(at) = same {
            return Err(vec![Problem::SameStation { at }]);
        }
        if n < 2 {
            return Err(vec![Problem::TooShort]);
        }
        let grade = |i: usize| (p[i + 1].z - p[i].z) / (p[i + 1].s - p[i].s);
        let half: Vec<(f64, bool)> = (0..n)
            .map(|i| match p[i].l {
                _ if i == 0 || i == n - 1 => (0.0, false),
                Some(l) => (l.max(0.0) / 2.0, false),
                None if p[i].k.is_some_and(|k| k > 0.0) => (p[i].k.unwrap_or(0.0) * (grade(i) - grade(i - 1)).abs() * 50.0, false),
                None => (auto(grade(i - 1), grade(i)) / 2.0, true),
            })
            .collect();
        let mut fitted = half.clone();
        for i in 0..n - 1 {
            let gap = p[i + 1].s - p[i].s;
            let [(a, auto_a), (b, auto_b)] = [half[i], half[i + 1]];
            if a + b <= gap {
                continue;
            }
            let fixed = if auto_a { 0.0 } else { a } + if auto_b { 0.0 } else { b };
            let k = (gap - fixed).max(0.0) / (a + b - fixed).max(1e-12);
            for (j, h, auto) in [(i, a, auto_a), (i + 1, b, auto_b)] {
                if auto {
                    fitted[j].0 = fitted[j].0.min(h * k);
                }
            }
        }
        let over = |i: &usize| Some(fitted[*i].0 + fitted[*i + 1].0 - (p[*i + 1].s - p[*i].s)).filter(|m| *m > FIT);
        let problems: Vec<Problem> =
            (0..n - 1).filter_map(|i| over(&i).map(|missing| Problem::VerticalOverlap { at: i, missing })).collect();
        if !problems.is_empty() {
            return Err(problems);
        }
        for (v, (h, _)) in p.iter_mut().zip(fitted) {
            v.l = Some(2.0 * h);
        }
        Ok(Profile { pvis: p })
    }

    /// Kilitli eğimleri uygular ve çizgiyi `fixed` noktalarından (istasyon, kot) geçirir: her nokta en yakın kilitsiz some'yi oynatır.
    /// Geçirilemeyen noktanın sırası ve kalan farkı hatadır.
    pub fn held(pvis: &[Pvi], fixed: &[[f64; 2]], auto: impl Fn(f64, f64) -> f64) -> Result<Vec<Pvi>, Vec<Problem>> {
        let mut p = pvis.to_vec();
        p.sort_by(|a, b| a.s.total_cmp(&b.s));
        let n = p.len();
        let locked = |p: &[Pvi], i: usize| p[i].grade.is_some_and(f64::is_finite) && i + 1 < n;
        // eğimi kilitli kolun ucu serbest değildir
        let mut free: Vec<usize> = (0..n).filter(|i| *i == 0 || !locked(&p, i - 1)).collect();
        let mut move_of = vec![];
        for (at, f) in fixed.iter().enumerate() {
            // kilitli kol bütünüyle başındaki some ile oynar
            let near = |i: &usize| {
                let mut end = *i;
                while end + 1 < n && locked(&p, end) {
                    end += 1;
                }
                (p[*i].s - f[0]).max(f[0] - p[end].s).max(0.0)
            };
            let best = (0..free.len()).min_by(|a, b| near(&free[*a]).total_cmp(&near(&free[*b])));
            let Some(k) = best else { return Err(vec![Problem::FixedLevel { at, missing: f64::NAN }]) };
            move_of.push(free.swap_remove(k));
        }
        let settle = |p: &mut Vec<Pvi>| {
            for i in 0..n.saturating_sub(1) {
                if let (true, Some(g)) = (locked(p, i), p[i].grade) {
                    p[i + 1].z = p[i].z + g / 100.0 * (p[i + 1].s - p[i].s);
                }
            }
        };
        settle(&mut p);
        for _ in 0..60 {
            for (f, i) in fixed.iter().zip(&move_of) {
                let miss = f[1] - Profile::new(&p, &auto)?.z(f[0]);
                let mut q = p.clone();
                q[*i].z += 0.01;
                settle(&mut q);
                let gain = (Profile::new(&q, &auto)?.z(f[0]) - (f[1] - miss)) / 0.01;
                if gain.abs() > 0.05 {
                    p[*i].z += miss / gain;
                    settle(&mut p);
                }
            }
        }
        let line = Profile::new(&p, &auto)?;
        let left = |(at, f): (usize, &[f64; 2])| {
            Some(f[1] - line.z(f[0])).filter(|m| m.abs() > 5e-4).map(|missing| Problem::FixedLevel { at, missing })
        };
        let bad: Vec<Problem> = fixed.iter().enumerate().filter_map(left).collect();
        if bad.is_empty() {
            Ok(p)
        } else {
            Err(bad)
        }
    }

    /// `i` ile `i + 1` arasındaki eğim (ondalık).
    pub fn grade(&self, i: usize) -> f64 {
        let [a, b] = [&self.pvis[i], &self.pvis[i + 1]];
        (b.z - a.z) / (b.s - a.s)
    }

    /// Düşey kurpların başı ve sonu.
    pub fn curve_ends(&self, i: usize) -> [f64; 2] {
        let (v, h) = (&self.pvis[i], self.pvis[i].l.unwrap_or(0.0) / 2.0);
        [v.s - h, v.s + h]
    }

    /// Proje kotu; uçların dışında uçtaki eğim sürer.
    pub fn z(&self, s: f64) -> f64 {
        let n = self.pvis.len();
        // s'den sonraki ilk some noktası; kurp onun iki yanında olabilir
        let i = self.pvis.partition_point(|v| v.s <= s).clamp(1, n - 1);
        for j in [i - 1, i] {
            let [a, b] = self.curve_ends(j);
            if j > 0 && j < n - 1 && s > a && s < b {
                let (g1, g2, v) = (self.grade(j - 1), self.grade(j), &self.pvis[j]);
                return v.z - g1 * (v.s - s) + (g2 - g1) * (s - a) * (s - a) / (2.0 * (b - a));
            }
        }
        self.pvis[i - 1].z + self.grade(i - 1) * (s - self.pvis[i - 1].s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pvi(s: f64, z: f64, l: Option<f64>) -> Pvi {
        Pvi { s, z, l, ..Default::default() }
    }

    /// Elle: %3 çıkış, %−2 iniş, L = 200 → kurp ortası sehimi A·L/8 = 1,25 m; tepe noktası baştan 120 m.
    #[test]
    fn vertical_curve_by_hand() {
        let p =
            Profile::new(&[pvi(800.0, 99.0, None), pvi(0.0, 100.0, None), pvi(300.0, 109.0, Some(200.0))], |_, _| unreachable!()).unwrap();
        assert!((p.z(300.0) - (109.0 - 0.05 * 200.0 / 8.0)).abs() < 1e-12);
        assert!((p.z(200.0) - 106.0).abs() < 1e-12 && (p.z(400.0) - 107.0).abs() < 1e-12);
        assert!((p.z(320.0) - (106.0 + 0.03 * 120.0 / 2.0)).abs() < 1e-12);
        assert!(p.z(319.0) < p.z(320.0) && p.z(321.0) < p.z(320.0));
        assert!((p.z(-10.0) - 99.7).abs() < 1e-12 && (p.z(900.0) - 97.0).abs() < 1e-12);
    }

    #[test]
    fn automatic_curves_shrink_to_fit_and_fixed_ones_report() {
        let v = |l| [pvi(0.0, 0.0, None), pvi(100.0, 5.0, l), pvi(150.0, 0.0, l), pvi(400.0, 0.0, None)];
        let p = Profile::new(&v(None), |_, _| 100.0).unwrap();
        assert!((p.curve_ends(1)[1] - p.curve_ends(2)[0]).abs() < 1e-9);
        let e = Profile::new(&v(Some(80.0)), |_, _| 0.0).unwrap_err();
        assert!(matches!(e[..], [Problem::VerticalOverlap { at: 1, missing }] if (missing - 30.0).abs() < 1e-9));
        assert_eq!(Profile::new(&[pvi(1.0, 0.0, None), pvi(1.0, 2.0, None)], |_, _| 0.0).unwrap_err(), [Problem::SameStation { at: 0 }]);
    }
}
