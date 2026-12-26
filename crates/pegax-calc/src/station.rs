//! İstasyon eşitliği (km atlaması): güzergâhın bir yerinden sonra istasyonlar başka bir değerden sürer.
//!
//! Hesap hep *kesintisiz* istasyonla yapılır (başlangıç + yol boyu; LandXML'in "internal" istasyonu). Eşitlik yalnız yazılan
//! değeri değiştirir: `yazılan = ±kesintisiz + kayma`, yön ve kayma her bölümde sabittir.

use serde::{Deserialize, Serialize};

/// `at`'taki geri istasyon, yazılışta `ahead` ileri istasyonuna eşittir.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Equation {
    /// kesintisiz istasyon
    pub at: f64,
    /// bundan sonraki istasyonların başladığı değer
    pub ahead: f64,
    /// bundan sonra istasyonlar azalır
    #[serde(default)]
    pub decreasing: bool,
}

/// Aynı yer sayılan uzaklık.
const SAME: f64 = 1e-6;

/// İki eşitlik arasındaki bölüm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    /// kesintisiz istasyonlar
    pub from: f64,
    pub to: f64,
    /// yazılan = `dir` · kesintisiz + `shift`
    pub shift: f64,
    /// +1 artan, −1 azalan
    pub dir: f64,
}

impl Region {
    /// Yazılan istasyon.
    pub fn shown(&self, at: f64) -> f64 {
        self.dir * at + self.shift
    }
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
    let mut out = vec![Region { from, to, shift, dir: 1.0 }];
    for e in equations {
        out.last_mut().expect("bir bölüm var").to = e.at;
        let dir = if e.decreasing { -1.0 } else { 1.0 };
        out.push(Region { from: e.at, to, shift: e.ahead - dir * e.at, dir });
    }
    out
}

/// Yazılan istasyonu `step`'in katı olan yerler: (kaçıncı kat, kesintisiz istasyon). Atlanan değerler çıkmaz, yinelenen iki kez çıkar.
pub fn multiples(regions: &[Region], step: f64) -> impl Iterator<Item = (f64, f64)> + '_ {
    regions.iter().flat_map(move |r| {
        // yol boyunca ilk kat; azalan bölümde katlar da azalır
        let first = (r.shown(r.from) / step * r.dir).ceil();
        let count = (r.shown(r.to) / step * r.dir - first).floor() + 2.0;
        let at = move |k: f64| (k, (k * step - r.shift) * r.dir);
        (0..count.max(0.0) as usize).map(move |i| at((first + i as f64) * r.dir)).filter(|m| m.1 <= r.to)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stations_jump_and_repeat() {
        let e = |at, ahead| Equation { at, ahead, decreasing: false };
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
        // 1+250'de 5+030'dan geriye sayılır, 1+350'de yeniden artar
        let v = [Equation { decreasing: true, ..e(1250.0, 5030.0) }, e(1350.0, 7000.0)];
        let r = regions(&v, 1000.0, 1500.0, 0.0);
        assert_eq!([r[1].shown(1250.0), r[1].shown(1350.0), r[2].shown(1360.0)], [5030.0, 4930.0, 7010.0]);
        let at: Vec<_> = multiples(&r, 50.0).skip(6).collect();
        assert_eq!(at, [(100.0, 1280.0), (99.0, 1330.0), (140.0, 1350.0), (141.0, 1400.0), (142.0, 1450.0), (143.0, 1500.0)]);
        // tek bölümde bütün katlar
        assert_eq!(multiples(&regions(&[], 0.0, 40.0, 5.0), 20.0).collect::<Vec<_>>(), [(1.0, 15.0), (2.0, 35.0)]);
        assert_eq!(multiples(&regions(&[], 1.0, 2.0, 0.0), 20.0).count(), 0);
    }
}
