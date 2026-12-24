//! İstasyon eşitliği (km atlaması): güzergâhın bir yerinden sonra istasyonlar başka bir değerden sürer.
//!
//! Hesap hep *kesintisiz* istasyonla yapılır (başlangıç + yol boyu; LandXML'in "internal" istasyonu). Eşitlik yalnız yazılan
//! değeri değiştirir: `yazılan = kesintisiz + kayma`, kayma her bölümde sabittir.

use serde::{Deserialize, Serialize};

/// `at`'taki geri istasyon, yazılışta `ahead` ileri istasyonuna eşittir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Equation {
    /// kesintisiz istasyon
    pub at: f64,
    /// bundan sonraki istasyonların başladığı değer
    pub ahead: f64,
}

/// Aynı yer sayılan uzaklık.
const SAME: f64 = 1e-6;

/// İki eşitlik arasındaki bölüm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// kesintisiz istasyonlar
    pub from: f64,
    pub to: f64,
    /// yazılan − kesintisiz
    pub shift: f64,
}

/// `from`–`to` arasında geçerli eşitlikler, yol sırasıyla; aynı yerdekilerden sonuncusu. Uçtakiler hiçbir yeri değiştirmez, atılır.
pub fn within(equations: &[Equation], from: f64, to: f64) -> Vec<Equation> {
    let inside = |e: &&Equation| e.ahead.is_finite() && e.at > from + SAME && e.at < to - SAME;
    let mut v: Vec<Equation> = equations.iter().filter(inside).copied().collect();
    v.sort_by(|a, b| a.at.total_cmp(&b.at));
    v.reverse();
    v.dedup_by(|b, a| a.at - b.at < SAME);
    v.reverse();
    v
}

/// `equations` [`within`]'den gelir; ilk bölümde yazılan, kesintisiz istasyonun `shift` fazlasıdır.
pub fn regions(equations: &[Equation], from: f64, to: f64, shift: f64) -> Vec<Region> {
    let mut out = vec![Region { from, to, shift }];
    for e in equations {
        out.last_mut().expect("bir bölüm var").to = e.at;
        out.push(Region { from: e.at, to, shift: e.ahead - e.at });
    }
    out
}

/// Yazılan istasyonu `step`'in katı olan yerler: (kaçıncı kat, kesintisiz istasyon). Atlanan değerler çıkmaz, yinelenen iki kez çıkar.
pub fn multiples(regions: &[Region], step: f64) -> impl Iterator<Item = (f64, f64)> + '_ {
    regions.iter().flat_map(move |r| {
        let first = ((r.from + r.shift) / step).ceil();
        let count = ((r.to + r.shift) / step - first).floor() + 2.0;
        (0..count.max(0.0) as usize).map(move |i| first + i as f64).map(move |k| (k, k * step - r.shift)).filter(|m| m.1 <= r.to)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stations_jump_and_repeat() {
        let e = |at, ahead| Equation { at, ahead };
        // 1+000 – 1+250 | 1+400 – 1+500 (ileri atlama) | 1+450 – … (geri dönme)
        let v = [e(1350.0, 1450.0), e(1250.0, 7.0), e(1250.0, 1400.0), e(1000.0, 5.0), e(1500.0, 5.0), e(1300.0, f64::NAN)];
        let v = within(&v, 1000.0, 1500.0);
        assert_eq!(v, [e(1250.0, 1400.0), e(1350.0, 1450.0)]);
        let r = regions(&v, 1000.0, 1500.0, 0.0);
        assert_eq!(
            r.iter().map(|r| (r.from, r.to, r.shift)).collect::<Vec<_>>(),
            [(1000.0, 1250.0, 0.0), (1250.0, 1350.0, 150.0), (1350.0, 1500.0, 100.0)]
        );
        let at: Vec<_> = multiples(&r, 100.0).collect();
        assert_eq!(at, [(10.0, 1000.0), (11.0, 1100.0), (12.0, 1200.0), (14.0, 1250.0), (15.0, 1350.0), (15.0, 1400.0), (16.0, 1500.0)]);
        // tek bölümde bütün katlar
        assert_eq!(multiples(&regions(&[], 0.0, 40.0, 5.0), 20.0).collect::<Vec<_>>(), [(1.0, 15.0), (2.0, 35.0)]);
        assert_eq!(multiples(&regions(&[], 1.0, 2.0, 0.0), 20.0).count(), 0);
    }
}
