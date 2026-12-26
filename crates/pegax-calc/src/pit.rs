//! Temel kazısı: çalışma boşluğu kadar büyütülmüş tabandan, isteğe bağlı bir palyeyle (berm) zemine çıkan şevler.
//!
//! Kazı yüzeyi tabandan yatay uzaklığın işlevidir ([`Slope::rise`]); dış köşelerde şev konidir. Hacim, zemin ile bu yüzey
//! arasında kare ağın hücre ortalarından toplanır; şevin zemine değdiği çizgi aynı farkın sıfır çizgisidir.

use crate::raster::{away, box_of, dist, inside, nearest, ring, signed_area, Raster, P2};
use pegax_geom::math::{atan2, cos, sin};
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};

/// Hesap ağının en çok hücresi ve en küçük hücresi, m.
const CELLS: f64 = 250_000.0;
const FINE: f64 = 0.05;
/// Kazının uzanabileceği en büyük yatay uzaklık, m.
const FAR: f64 = 2000.0;
/// Tarama ve palye çizgilerinin taban boyunca aralığı en çok bu kadar yere bölünür.
const MARKS: f64 = 400.0;

/// Berm: tabandan yüksekliği, genişliği ve üstündeki şevin eğimi (yatay : 1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Berm {
    pub height: f64,
    pub width: f64,
    pub slope: f64,
}
/// Şev profili; `slope` yatay : 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slope {
    pub slope: f64,
    pub berm: Option<Berm>,
}
impl Slope {
    /// Tabandan `d` uzakta kazı yüzeyinin tabandan yüksekliği.
    pub fn rise(&self, d: f64) -> f64 {
        let up = |d: f64, n: f64| if d <= 0.0 { 0.0 } else { d / n };
        match self.berm {
            None => up(d, self.slope),
            Some(b) => {
                let [t1, t2] = self.berm_at(b);
                if d <= t1 {
                    up(d, self.slope)
                } else {
                    b.height + up(d - t2, b.slope)
                }
            }
        }
    }
    /// Bermin iç ve dış kenarının tabandan uzaklığı.
    fn berm_at(&self, b: Berm) -> P2 {
        [self.slope * b.height, self.slope * b.height + b.width]
    }
    fn valid(&self) -> bool {
        let good = |v: f64, lo: f64, hi: f64| (lo..=hi).contains(&v);
        // dik kazı (0) düşey duvar olarak hesaplanabilir
        good(self.slope, 0.0, 20.0)
            && self.berm.is_none_or(|b| good(b.height, 0.01, 100.0) && good(b.width, 0.0, 100.0) && good(b.slope, 0.0, 20.0))
    }
}

/// Zeminden derinliğe göre kazı sınıfı; `to` yoksa dibe kadar.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Soil {
    pub name: String,
    pub to: Option<f64>,
    pub swell: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Input<'a> {
    /// temelin dış çizgisi
    pub foundation: &'a [P2],
    /// kazı tabanının kotu
    pub bottom: f64,
    /// çalışma boşluğu
    pub gap: f64,
    pub slope: Slope,
    pub soils: &'a [Soil],
    /// parsel sınırı
    pub parcel: Option<&'a [P2]>,
}

/// Parselin şevin aştığı kenarı.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Over {
    pub edge: usize,
    /// kenarın dışa baktığı yön, doğudan saat yönünün tersine derece
    pub facing: f64,
    pub distance: f64,
    /// kenarın kazıda kalan uzunluğu
    pub length: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pit {
    pub base: Vec<P2>,
    pub volume: f64,
    pub base_area: f64,
    /// kazı ağzının alanı
    pub top_area: f64,
    /// tabanda en az ve en çok derinlik; eksi: zemin tabanın altında
    pub depth: P2,
    /// [`Input::soils`] sırasında, yerinde
    pub soils: Vec<f64>,
    pub cell: f64,
    pub berm_length: f64,
    /// şevin zemine değdiği çizgiler
    pub mouth: Vec<Vec<P2>>,
    /// bermin iç ve dış kenarı
    pub berms: Vec<Vec<P2>>,
    /// şev taraması
    pub hatch: Vec<[P2; 2]>,
    pub over: Vec<Over>,
    /// kazı, zemini bilinmeyen yere taşıyor
    pub clipped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Fault {
    /// değer sınırın dışında
    Invalid,
    /// temel çizgisi kapalı, basit bir çokgen değil ya da boşluk kadar büyütülemiyor
    Shape,
    /// tabanda zemin yok
    Ground,
    /// şev, sınır uzaklıkta zemine değmiyor
    Open,
}

/// Çokgeni köşeleri uzatarak dışa büyütür; çok sivri köşe pahlanır.
pub fn grow(r: &[P2], gap: f64) -> Option<Vec<P2>> {
    let r = ring(r)?;
    if gap == 0.0 {
        return Some(r);
    }
    let n = r.len();
    let normal = |i: usize| {
        let (a, b) = (r[i], r[(i + 1) % n]);
        let l = dist(a, b);
        [(b[1] - a[1]) / l, (a[0] - b[0]) / l]
    };
    let mut out = vec![];
    for (i, p) in r.iter().enumerate() {
        let (u, v) = (normal((i + n - 1) % n), normal(i));
        let k = 1.0 + u[0] * v[0] + u[1] * v[1];
        if k > 0.2 {
            out.push([0, 1].map(|j| p[j] + gap * (u[j] + v[j]) / k));
        } else {
            out.extend([u, v].map(|w| [p[0] + gap * w[0], p[1] + gap * w[1]]));
        }
    }
    // dar girintide kenarlar birbirini geçer
    ring(&out).filter(|o| signed_area(o) > signed_area(&r))
}

/// Taban çevresindeki yerler ve dışa yönleri: kenarlarda dik, dış köşelerde yelpaze.
fn rays(base: &[P2]) -> Vec<(P2, P2)> {
    let n = base.len();
    let around: f64 = (0..n).map(|i| dist(base[i], base[(i + 1) % n])).sum();
    let step = (around / MARKS).max(0.5);
    let facing = |i: usize| {
        let (a, b) = (base[i], base[(i + 1) % n]);
        atan2(a[0] - b[0], b[1] - a[1])
    };
    let mut out = vec![];
    for i in 0..n {
        let (a, b) = (base[i], base[(i + 1) % n]);
        let (from, to) = (facing((i + n - 1) % n), facing(i));
        let turn = (to - from + PI).rem_euclid(TAU) - PI;
        if turn > 0.0 {
            let k = (turn / (PI / 18.0)).ceil();
            out.extend((0..k as usize).map(|j| {
                let w = from + turn * j as f64 / k;
                (a, [cos(w), sin(w)])
            }));
        }
        let k = (dist(a, b) / step).round().max(1.0);
        let start = if turn > 0.0 { 0 } else { 1 };
        out.extend((start..k as usize).map(|j| {
            let t = j as f64 / k;
            ([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t], [cos(to), sin(to)])
        }));
    }
    out
}

fn step(p: P2, u: P2, t: f64) -> P2 {
    [p[0] + u[0] * t, p[1] + u[1] * t]
}

pub fn solve(ground: impl Fn(f64, f64) -> f64, input: &Input) -> Result<Pit, Fault> {
    let good = input.soils.iter().all(|s| s.swell.is_finite() && s.swell >= 1.0 && s.to.is_none_or(|t| t > 0.0));
    if !(input.slope.valid() && input.bottom.is_finite() && (0.0..=100.0).contains(&input.gap) && good) {
        return Err(Fault::Invalid);
    }
    let base = grow(input.foundation, input.gap).ok_or(Fault::Shape)?;
    let depth = |p: P2| ground(p[0], p[1]) - input.bottom - input.slope.rise(away(&base, p));
    let raster = Raster::settle(box_of(&base), FINE, CELLS, depth, |v| v > 0.0).ok_or(Fault::Open)?;
    let one = raster.cell * raster.cell;
    let mut out = Pit { soils: vec![0.0; input.soils.len()], cell: raster.cell, base_area: signed_area(&base), ..Default::default() };
    out.depth = [f64::INFINITY, f64::NEG_INFINITY];
    for (k, d) in raster.v.iter().enumerate() {
        let p = raster.center(k);
        if d.is_nan() {
            // yalnız tabanın içi kesin kazıdır
            out.clipped |= inside(&base, p);
            continue;
        }
        if *d > 0.0 {
            out.volume += d * one;
            out.top_area += one;
            let mut from = 0.0f64;
            for (s, v) in input.soils.iter().zip(&mut out.soils) {
                let to = s.to.unwrap_or(f64::INFINITY);
                *v += (d.min(to) - from).max(0.0) * one;
                from = from.max(to);
            }
        }
    }
    let corner = base.iter().map(|p| ground(p[0], p[1]) - input.bottom);
    let middle = (0..raster.v.len()).filter(|k| inside(&base, raster.center(*k))).map(|k| raster.v[k]);
    corner.chain(middle).filter(|d| !d.is_nan()).for_each(|d| out.depth = [out.depth[0].min(d), out.depth[1].max(d)]);
    if out.depth[0] > out.depth[1] {
        return Err(Fault::Ground);
    }
    out.mouth = raster.contour(0.0);
    out.clipped |= raster.clipped(|v| v > 0.0);

    // tarama ve berm: taban çevresinden dışa; içe dönük köşede başka kenara yaklaşan yer atlanır
    let rays = rays(&base);
    let own = |p: P2, u: P2, t: f64| away(&base, step(p, u, t)) > t - 1e-6 * (1.0 + t);
    let reach: Vec<f64> = rays
        .iter()
        .map(|(p, u)| {
            let at = |t: f64| depth(step(*p, *u, t + 1e-9));
            let mut t = 0.0;
            let dt = 0.1f64.max(raster.cell);
            while t < FAR && at(t + dt) > 0.0 && own(*p, *u, t + dt) {
                t += dt;
            }
            let (mut lo, mut hi) = (t, t + dt);
            for _ in 0..30 {
                let m = (lo + hi) / 2.0;
                *(if at(m) > 0.0 && own(*p, *u, m) { &mut lo } else { &mut hi }) = m;
            }
            lo
        })
        .collect();
    let berm = input.slope.berm.map(|b| input.slope.berm_at(b));
    for (i, ((p, u), t)) in rays.iter().zip(&reach).enumerate().filter(|r| r.0 % 2 == 0 && *r.1 .1 > 0.05) {
        let f = if i % 4 == 0 { 1.0 } else { 0.5 };
        let first = berm.map_or(*t, |b| t.min(b[0]));
        out.hatch.push([*p, step(*p, *u, first * f)]);
        if let Some([_, t2]) = berm.filter(|b| *t > b[1]) {
            out.hatch.push([step(*p, *u, t2), step(*p, *u, t2 + (t - t2) * f)]);
        }
    }
    for (side, d) in berm.into_iter().flatten().enumerate() {
        let mut run: Vec<P2> = vec![];
        let n = rays.len();
        // bermin kesildiği bir yerden başlanır ki parça bölünmesin
        let first = (0..n).find(|i| reach[*i] <= d);
        let start = first.unwrap_or(0);
        let mut runs = vec![];
        for j in 0..=n {
            let i = (start + j) % n;
            if reach[i] > d {
                run.push(step(rays[i].0, rays[i].1, d));
            } else if !run.is_empty() {
                runs.push(std::mem::take(&mut run));
            }
        }
        runs.push(run);
        runs.retain(|r| r.len() > 1);
        if side == 0 {
            out.berm_length = runs.iter().flat_map(|r| r.windows(2)).map(|w| dist(w[0], w[1])).sum();
        }
        out.berms.extend(runs);
    }
    if let Some(parcel) = input.parcel {
        let parcel = ring(parcel).ok_or(Fault::Shape)?;
        let mut far = vec![0.0f64; parcel.len()];
        for p in out.mouth.iter().flatten().filter(|p| !inside(&parcel, **p)) {
            let (q, i) = nearest(&parcel, *p);
            far[i] = far[i].max(dist(q, *p));
        }
        for (edge, distance) in far.into_iter().enumerate().filter(|f| f.1 > 0.005) {
            let (a, b) = (parcel[edge], parcel[(edge + 1) % parcel.len()]);
            let l = dist(a, b);
            let n = (l / 0.1).ceil().min(20_000.0);
            let on = (0..n as usize).filter(|i| depth(step(a, [b[0] - a[0], b[1] - a[1]], (*i as f64 + 0.5) / n)) > 0.0).count();
            let facing = atan2(a[0] - b[0], b[1] - a[1]).to_degrees();
            out.over.push(Over { edge, facing, distance, length: l * on as f64 / n });
        }
    }
    out.base = base;
    Ok(out)
}

/// `a`–`b` boyunca (uzaklık, zemin, kazı) kotları; kazının dışında ikisi eşittir.
pub fn section(ground: impl Fn(f64, f64) -> f64, base: &[P2], bottom: f64, slope: &Slope, [a, b]: [P2; 2]) -> Vec<[f64; 3]> {
    let l = dist(a, b);
    let n = (l / 0.1).ceil().clamp(1.0, 4000.0);
    let at = |i: usize| {
        let t = i as f64 / n;
        let p = step(a, [b[0] - a[0], b[1] - a[1]], t);
        let g = ground(p[0], p[1]);
        [l * t, g, g.min(bottom + slope.rise(away(base, p)))]
    };
    (0..=n as usize).map(at).filter(|p| !p[1].is_nan()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const O: P2 = [465_000.0, 4_204_000.0];
    fn at(p: &[P2]) -> Vec<P2> {
        p.iter().map(|q| [O[0] + q[0], O[1] + q[1]]).collect()
    }
    fn soils() -> Vec<Soil> {
        let s = |name: &str, to, swell| Soil { name: name.into(), to, swell };
        vec![s("bitkisel", Some(0.3), 1.25), s("toprak", Some(2.5), 1.25), s("kaya", None, 1.5)]
    }
    #[track_caller]
    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} ≠ {b}");
    }

    /// Düz zemin, bermsiz: V = A·h + Ç·n·h²/2 + π·n²·h³/3 (köşelerde koni).
    #[test]
    fn flat_ground_matches_the_closed_form() {
        let f = at(&[[0.0, 0.0], [20.0, 0.0], [20.0, 12.0], [0.0, 12.0]]);
        let (h, n) = (3.0, 1.5);
        let slope = Slope { slope: n, berm: None };
        let soils = soils();
        let p = solve(|_, _| 100.0, &Input { foundation: &f, bottom: 97.0, gap: 1.0, slope, soils: &soils, parcel: None }).unwrap();
        let (a, c) = (22.0 * 14.0, 72.0);
        near(p.volume, a * h + c * n * h * h / 2.0 + PI * n * n * h * h * h / 3.0, 1e-3);
        near(p.top_area, a + c * n * h + PI * (n * h) * (n * h), 2e-3);
        near(p.base_area, a, 1e-9);
        assert_eq!(p.depth.map(|d| (d * 1e6).round() / 1e6), [3.0, 3.0]);
        // sınıflar toplamı hacimdir; en üst sınıf ağzın 0,3 m'si
        near(p.soils.iter().sum(), p.volume, 1e-9);
        let below = |h: f64| a * h + c * n * h * h / 2.0 + PI * n * n * h * h * h / 3.0;
        near(p.soils[2], below(0.5), 5e-3);
        near(p.soils[0], below(3.0) - below(2.7), 5e-3);
        assert_eq!((p.mouth.len(), p.berms.len(), p.clipped), (1, 0, false));
        let m = &p.mouth[0];
        assert!(m.iter().all(|q| (away(&p.base, *q) - n * h).abs() < 0.03), "ağız tabandan n·h uzakta");
    }

    /// Bermli profil: alt ve üst parça ayrı ayrı kapalı formülle.
    #[test]
    fn berm_volume_and_length() {
        let f = at(&[[0.0, 0.0], [24.0, 0.0], [24.0, 16.0], [0.0, 16.0]]);
        let slope = Slope { slope: 1.0, berm: Some(Berm { height: 2.5, width: 1.5, slope: 1.5 }) };
        let p = solve(|_, _| 100.0, &Input { foundation: &f, bottom: 96.0, gap: 1.0, slope, soils: &[], parcel: None }).unwrap();
        let (a, c) = (26.0 * 18.0, 88.0);
        // d uzağa genişlemiş tabanın alanı: A + Ç·d + π·d²
        let prism = |d: f64, n: f64, h: f64| {
            let (a, c) = (a + c * d + PI * d * d, c + TAU * d);
            a * h + c * n * h * h / 2.0 + PI * n * n * h * h * h / 3.0
        };
        near(p.volume, prism(0.0, 1.0, 2.5) + prism(4.0, 1.5, 1.5), 1e-3);
        assert_eq!(p.berms.len(), 2);
        // yaylar 10°'lik kirişlerle ölçülür
        near(p.berm_length, c + TAU * 2.5, 3e-3);
        assert_eq!([0.0, 1.0, 2.5, 3.9, 4.0, 5.5].map(|d| slope.rise(d)), [0.0, 1.0, 2.5, 2.5, 2.5, 3.5]);
    }

    /// Eğik zeminde tasarımdaki örnek (24 × 16 radye, %5 ve %2 eğim): tasarımın kendi 0,2 m ağıyla bulduğu sayılar.
    #[test]
    fn sloping_ground_of_the_design_example() {
        let ground = |x: f64, y: f64| 924.0 + 0.05 * (x - O[0] - 20.0) - 0.02 * (y - O[1] - 15.0);
        let f = at(&[[4.0, 7.0], [28.0, 7.0], [28.0, 23.0], [4.0, 23.0]]);
        let parcel = at(&[[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]]);
        let slope = Slope { slope: 1.0, berm: Some(Berm { height: 2.5, width: 1.5, slope: 1.5 }) };
        let soils = soils();
        let input = Input { foundation: &f, bottom: 921.1, gap: 1.0, slope, soils: &soils, parcel: Some(&parcel) };
        let p = solve(ground, &input).unwrap();
        near(p.volume, 1709.7, 2e-3);
        near(p.top_area, 861.1, 3e-3);
        near(p.soils[0], 249.0, 4e-3);
        near(p.soils[1], 1316.5, 2e-3);
        near(p.soils[2], 144.1, 5e-3);
        near(p.berm_length, 59.3, 2e-2);
        assert_eq!(p.depth.map(|d| (d * 100.0).round() / 100.0), [1.87, 3.53]);
        assert_eq!(p.over, []);
        // taban 1 m inince doğuda ve güneyde parsel aşılır
        let deep = solve(ground, &Input { bottom: 919.6, ..input }).unwrap();
        let south = deep.over.iter().find(|o| (o.facing + 90.0).abs() < 1e-9).expect("güney kenarı");
        // güneyde en uzak nokta: t = kot farkı − berm; şev konisinin ucu taban kenarının doğu köşesindedir
        assert!(south.distance > 0.5 && south.length > 10.0, "{south:?}");
        let cut = section(ground, &p.base, 921.1, &slope, [[O[0] - 3.0, O[1] + 15.0], [O[0] + 43.0, O[1] + 15.0]]);
        assert!(cut.iter().any(|c| (c[2] - 921.1).abs() < 1e-9) && cut[0][1] == cut[0][2]);
    }

    /// İçbükey temel: girintide iki şev birleşir; hacim, tabana uzaklığın kaba ağdaki toplamıdır.
    #[test]
    fn concave_foundation_and_faults() {
        let l = at(&[[0.0, 0.0], [20.0, 0.0], [20.0, 8.0], [8.0, 8.0], [8.0, 20.0], [0.0, 20.0]]);
        let slope = Slope { slope: 1.0, berm: None };
        let input = Input { foundation: &l, bottom: 98.0, gap: 0.0, slope, soils: &[], parcel: None };
        let p = solve(|_, _| 100.0, &input).unwrap();
        // beş dış köşe çeyrek koni; içe dönük köşede iki şevin çakışan parçası bir kez: h³/3 iki prizmadan düşülür
        let (a, c, h) = (256.0, 80.0, 2.0);
        near(p.volume, a * h + c * h * h / 2.0 + 5.0 / 4.0 * PI * h * h * h / 3.0 - h * h * h / 3.0, 2e-3);
        assert_eq!(p.mouth.len(), 1);
        let bow = at(&[[0.0, 0.0], [10.0, 10.0], [10.0, 0.0], [0.0, 10.0]]);
        assert_eq!(solve(|_, _| 100.0, &Input { foundation: &bow, ..input.clone() }), Err(Fault::Shape));
        assert_eq!(solve(|_, _| f64::NAN, &input), Err(Fault::Ground));
        assert!(solve(|x, _| if x < O[0] + 21.0 { 100.0 } else { f64::NAN }, &input).unwrap().clipped);
        // zemin şevden hızlı yükseliyor
        assert_eq!(solve(|x, _| 100.0 + 2.0 * (x - O[0]), &input), Err(Fault::Open));
    }
}
