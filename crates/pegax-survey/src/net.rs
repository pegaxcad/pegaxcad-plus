//! Yatay ve düşey ağların dengelenmesi.

use crate::lsq::{self, Fit, Row};
use crate::{azimuth, distance, wrap, P2};

/// Yatay ölçü; noktalar sırayla anılır.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seen {
    /// aynı duruşun (`set`) doğrultusu
    Direction {
        set: usize,
        from: usize,
        to: usize,
    },
    Distance {
        from: usize,
        to: usize,
    },
    Azimuth {
        from: usize,
        to: usize,
    },
    /// `at` noktasında `from`'dan `to`'ya, saat yönünde
    Angle {
        at: usize,
        from: usize,
        to: usize,
    },
}
#[derive(Clone, Copy, Debug)]
pub struct Obs {
    pub seen: Seen,
    /// rad ya da m
    pub value: f64,
    pub sigma: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// ölçüler noktaları belirlemeye yetmiyor
    Singular,
    /// yaklaşık koordinatlar kötü: yineleme yakınsamadı
    Diverged,
    /// [`lsq::MAX`]
    TooLarge,
}

#[derive(Clone, Debug)]
pub struct Adjusted {
    pub xy: Vec<P2>,
    /// noktaların kovaryansı [xx, xy, yy], m² (sonsal); değişmez noktada 0
    pub cov: Vec<[f64; 3]>,
    pub fit: Fit,
}

/// `fixed` olmayan noktaların koordinatları; `xy` yaklaşık değerlerdir. Ağın datumu değişmez noktalardır.
pub fn adjust(xy: &[P2], fixed: &[bool], obs: &[Obs]) -> Result<Adjusted, Fault> {
    let mut xy = xy.to_vec();
    let mut col = vec![usize::MAX; xy.len()];
    let mut n = 0;
    for (c, _) in col.iter_mut().zip(fixed).filter(|(_, f)| !**f) {
        *c = n;
        n += 2;
    }
    let sets = obs.iter().filter_map(|o| if let Seen::Direction { set, .. } = o.seen { Some(set + 1) } else { None }).max().unwrap_or(0);
    let total = n + sets;
    if total > lsq::MAX {
        return Err(Fault::TooLarge);
    }
    let mut turn: Vec<Option<f64>> = vec![None; sets];
    for step in 0..50 {
        let mut rows = Vec::with_capacity(obs.len());
        for o in obs {
            let mut r = Row { a: vec![], l: 0.0, sigma: o.sigma };
            // semtin türevi: ∂t/∂E = cos t / s, ∂t/∂N = −sin t / s
            let mut bearing = |from: usize, to: usize, sign: f64| {
                let (dx, dy) = (xy[to][0] - xy[from][0], xy[to][1] - xy[from][1]);
                let s2 = dx * dx + dy * dy;
                for (p, k) in [(to, sign), (from, -sign)] {
                    if col[p] != usize::MAX {
                        r.a.extend([(col[p], k * dy / s2), (col[p] + 1, -k * dx / s2)]);
                    }
                }
                azimuth(xy[from], xy[to])
            };
            r.l = match o.seen {
                Seen::Direction { set, from, to } => {
                    let t = bearing(from, to, 1.0);
                    let w = *turn[set].get_or_insert(t - o.value);
                    r.a.push((n + set, -1.0));
                    wrap(o.value + w - t)
                }
                Seen::Azimuth { from, to } => wrap(o.value - bearing(from, to, 1.0)),
                Seen::Angle { at, from, to } => {
                    let t = bearing(at, to, 1.0) - bearing(at, from, -1.0);
                    wrap(o.value - t)
                }
                Seen::Distance { from, to } => {
                    let s = distance(xy[from], xy[to]);
                    for (p, k) in [(to, 1.0), (from, -1.0)] {
                        if col[p] != usize::MAX {
                            r.a.extend([(col[p], k * (xy[to][0] - xy[from][0]) / s), (col[p] + 1, k * (xy[to][1] - xy[from][1]) / s)]);
                        }
                    }
                    o.value - s
                }
            };
            if r.a.iter().any(|a| !a.1.is_finite()) {
                return Err(Fault::Singular);
            }
            merge(&mut r.a);
            rows.push(r);
        }
        let fit = lsq::fit(total, &rows).ok_or(Fault::Singular)?;
        let mut biggest = 0f64;
        for (p, c) in xy.iter_mut().zip(&col).filter(|(_, c)| **c != usize::MAX) {
            for (v, d) in p.iter_mut().zip(&fit.x[*c..]) {
                *v += d;
                biggest = biggest.max(d.abs());
            }
        }
        for (t, x) in turn.iter_mut().zip(&fit.x[n..]) {
            *t = t.map(|t| t + x);
        }
        if !biggest.is_finite() {
            return Err(Fault::Diverged);
        }
        // mikrometrenin altı; bir kez daha yenilenen katsayılar sonucu etkilemez
        if biggest < 1e-6 && step > 0 {
            let s2 = fit.s0 * fit.s0;
            let cov =
                col.iter()
                    .map(|c| if *c == usize::MAX { [0.0; 3] } else { [(0, 0), (0, 1), (1, 1)].map(|(i, j)| s2 * fit.q(c + i, c + j)) });
            return Ok(Adjusted { cov: cov.collect(), xy, fit });
        }
    }
    Err(Fault::Diverged)
}

/// Aynı bilinmeyenin katsayıları toplanır (açıda durulan nokta iki kez geçer).
fn merge(a: &mut Vec<(usize, f64)>) {
    a.sort_by_key(|e| e.0);
    a.dedup_by(|b, a| {
        let same = a.0 == b.0;
        if same {
            a.1 += b.1;
        }
        same
    });
}

/// Yükseklik farkı: `to − from`.
#[derive(Clone, Copy, Debug)]
pub struct Rise {
    pub from: usize,
    pub to: usize,
    pub value: f64,
    pub sigma: f64,
}

#[derive(Clone, Debug)]
pub struct Heights {
    /// belirlenebilen noktaların yüksekliği ve standart sapması
    pub z: Vec<Option<(f64, f64)>>,
    /// ölçülerin düzeltmeleri; kullanılmayan ölçüde yok
    pub v: Vec<Option<f64>>,
    pub fit: Option<Fit>,
}
/// Yüksekliği bilinen bir noktaya bağlanmayan noktalar belirsiz kalır.
pub fn level(known: &[Option<f64>], obs: &[Rise]) -> Result<Heights, Fault> {
    // bilinenlerden ölçülerle ulaşılan yaklaşık yükseklikler
    let mut z = known.to_vec();
    loop {
        let mut grew = false;
        for o in obs {
            match (z[o.from], z[o.to]) {
                (Some(a), None) => z[o.to] = Some(a + o.value),
                (None, Some(b)) => z[o.from] = Some(b - o.value),
                _ => continue,
            }
            grew = true;
        }
        if !grew {
            break;
        }
    }
    let mut col = vec![usize::MAX; z.len()];
    let mut n = 0;
    for i in 0..z.len() {
        if z[i].is_some() && known[i].is_none() {
            col[i] = n;
            n += 1;
        }
    }
    if n > lsq::MAX {
        return Err(Fault::TooLarge);
    }
    let mut rows = vec![];
    let mut used = vec![];
    for (k, o) in obs.iter().enumerate() {
        let (Some(a), Some(b)) = (z[o.from], z[o.to]) else { continue };
        let ends = [(col[o.to], 1.0), (col[o.from], -1.0)];
        let mut r = Row { a: ends.into_iter().filter(|e| e.0 != usize::MAX).collect(), l: o.value - (b - a), sigma: o.sigma };
        merge(&mut r.a);
        rows.push(r);
        used.push(k);
    }
    let mut out = Heights { z: known.iter().map(|k| k.map(|z| (z, 0.0))).collect(), v: vec![None; obs.len()], fit: None };
    if rows.is_empty() {
        return Ok(out);
    }
    let fit = lsq::fit(n, &rows).ok_or(Fault::Singular)?;
    for (i, c) in col.iter().enumerate().filter(|(_, c)| **c != usize::MAX) {
        out.z[i] = z[i].map(|v| (v + fit.x[*c], fit.s0 * fit.q(*c, *c).sqrt()));
    }
    used.iter().zip(&fit.v).for_each(|(k, v)| out.v[*k] = Some(*v));
    out.fit = Some(fit);
    Ok(out)
}
