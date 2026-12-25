//! İki koordinat sistemi arasında iki boyutlu dönüşüm: benzerlik (Helmert, 4 parametre) ve afin (6 parametre).

use crate::{distance, number, P2};
use pegax_geom::math::{atan2, hypot, pow};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Common {
    pub name: String,
    pub from: P2,
    pub to: P2,
}
/// `ad Y X Y′ X′` satırları ve okunamayan satır numaraları.
pub fn parse(text: &str) -> (Vec<Common>, Vec<usize>) {
    let (mut out, mut bad) = (vec![], vec![]);
    for (k, l) in text.lines().enumerate() {
        let f: Vec<&str> = l.split('#').next().unwrap_or("").split_whitespace().collect();
        let v: Option<Vec<f64>> = f.iter().skip(1).map(|s| number(s)).collect();
        match v.as_deref() {
            _ if f.is_empty() => {}
            Some([a, b, c, d]) => out.push(Common { name: f[0].to_owned(), from: [*a, *b], to: [*c, *d] }),
            _ => bad.push(k + 1),
        }
    }
    (out, bad)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Fitted {
    /// x' = m[0]·x + m[1]·y + m[2]; y' = m[3]·x + m[4]·y + m[5]
    pub m: [f64; 6],
    /// eksenlerin ölçeği; benzerlikte eşit
    pub scale: P2,
    /// x ekseninin dönüklüğü, saat yönünde artı, rad
    pub turn: f64,
    /// ortak noktalarda [dY, dX]: dönüşen − verilen, m
    pub residuals: Vec<P2>,
    /// koordinat başına standart sapma; fazla nokta yoksa yok
    pub s0: Option<f64>,
    /// çıkarılınca kalanların uyumu anlamlı düzelen nokta: dışlanması önerilir
    pub suspect: Option<usize>,
}
impl Fitted {
    pub fn apply(&self, p: P2) -> P2 {
        let m = self.m;
        [m[0] * p[0] + m[1] * p[1] + m[2], m[3] * p[0] + m[4] * p[1] + m[5]]
    }
}

/// Birer birer çıkarınca kalan noktaların kareler toplamı en çok düşen. Düşüşün rastlantı olma olasılığı, iki koordinat için
/// F(2, m) dağılımından kapalı biçimde `(kalan / bütün)^(m/2)`'dir; nokta sayısıyla çarpılıp (Bonferroni) yüzde birle
/// karşılaştırılır. Bir santimetreden küçük uyuşmazlık önerilmez.
fn suspect(pairs: &[Common], affine: bool, s0: f64) -> Option<usize> {
    let free = |n: usize| (2 * n) as f64 - if affine { 6.0 } else { 4.0 };
    let (n, m) = (pairs.len(), free(pairs.len() - 1));
    let all = s0 * s0 * free(n);
    let without = |i: usize| {
        let rest: Vec<Common> = pairs.iter().enumerate().filter(|(k, _)| *k != i).map(|(_, p)| p.clone()).collect();
        let f = solve(&rest, affine)?;
        Some((i, f.s0? * f.s0? * m, distance(f.apply(pairs[i].from), pairs[i].to)))
    };
    let (i, rest, off) = (0..n).filter_map(without).min_by(|a, b| a.1.total_cmp(&b.1))?;
    let chance = pow(rest / all, m / 2.0) * n as f64;
    (off > 0.01 && chance < 0.01).then_some(i)
}

pub fn fit(pairs: &[Common], affine: bool) -> Option<Fitted> {
    let mut f = solve(pairs, affine)?;
    f.suspect = f.s0.and_then(|s| suspect(pairs, affine, s));
    Some(f)
}

/// `None`: nokta yetmiyor (2; afinde 3) ya da üst üste (afinde aynı doğruda).
fn solve(pairs: &[Common], affine: bool) -> Option<Fitted> {
    let n = pairs.len() as f64;
    if pairs.len() < if affine { 3 } else { 2 } {
        return None;
    }
    let mean = |f: fn(&Common) -> P2| {
        let o = f(&pairs[0]);
        [0, 1].map(|k| o[k] + pairs.iter().map(|p| f(p)[k] - o[k]).sum::<f64>() / n)
    };
    let (a, b) = (mean(|p| p.from), mean(|p| p.to));
    // ağırlık merkezine göre toplamlar
    let sum = |f: &dyn Fn(P2, P2) -> f64| {
        pairs.iter().map(|p| f([p.from[0] - a[0], p.from[1] - a[1]], [p.to[0] - b[0], p.to[1] - b[1]])).sum::<f64>()
    };
    let (xx, xy, yy) = (sum(&|p, _| p[0] * p[0]), sum(&|p, _| p[0] * p[1]), sum(&|p, _| p[1] * p[1]));
    let (r, unknowns) = if affine {
        let det = xx * yy - xy * xy;
        if det <= 1e-10 * (xx + yy) * (xx + yy) {
            return None;
        }
        let row = |k: usize| {
            let (u, v) = (sum(&|p, q| p[0] * q[k]), sum(&|p, q| p[1] * q[k]));
            [(u * yy - v * xy) / det, (v * xx - u * xy) / det]
        };
        ([row(0), row(1)], 6.0)
    } else {
        let s = xx + yy;
        let (c, d) = (sum(&|p, q| p[0] * q[0] + p[1] * q[1]) / s, sum(&|p, q| p[1] * q[0] - p[0] * q[1]) / s);
        if !(c.is_finite() && d.is_finite() && s > 0.0) {
            return None;
        }
        ([[c, d], [-d, c]], 4.0)
    };
    let shift = [0, 1].map(|k| b[k] - r[k][0] * a[0] - r[k][1] * a[1]);
    let m = [r[0][0], r[0][1], shift[0], r[1][0], r[1][1], shift[1]];
    // düzeltmeler ağırlık merkezinden: büyük koordinatta basamak yitmez
    let residuals: Vec<P2> = pairs
        .iter()
        .map(|p| {
            let d = [p.from[0] - a[0], p.from[1] - a[1]];
            [0, 1].map(|k| r[k][0] * d[0] + r[k][1] * d[1] - (p.to[k] - b[k]))
        })
        .collect();
    let free = 2.0 * n - unknowns;
    let square: f64 = residuals.iter().map(|r| r[0] * r[0] + r[1] * r[1]).sum();
    Some(Fitted {
        m,
        scale: [hypot(r[0][0], r[1][0]), hypot(r[0][1], r[1][1])],
        turn: atan2(-r[1][0], r[0][0]),
        residuals,
        s0: (free > 0.0).then(|| (square / free).sqrt()),
        suspect: None,
    })
}
