//! Klasik poligon hesabı ve hata sınırları: Büyük Ölçekli Harita ve Harita Bilgileri Üretim Yönetmeliği, madde 27.

use crate::solve::{small, Reduced, Settings};
use crate::{azimuth, mean_angle, wrap, GON, P2};
use pegax_geom::math::{cos, hypot, sin};
use serde::Serialize;
use std::f64::consts::{PI, TAU};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// geçkide en az iki nokta olmalı
    Short,
    /// ilk nokta ya da ilk bakılan nokta bilinen değil
    Start(String),
    /// noktada öndeki ve gerideki noktaya birlikte bakan duruş yok
    Angle(String),
    /// iki nokta arasında uzaklık yok
    Distance(String, String),
}

/// Hata ve sınırı.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Close {
    pub value: f64,
    pub limit: f64,
    pub ok: bool,
}
impl Close {
    fn new(value: f64, limit: f64) -> Close {
        Close { value, limit, ok: value.abs() <= limit }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Leg {
    pub name: String,
    /// kırılma açısı ve sonraki kenarın semti, defterin biriminde (düzeltilmiş)
    pub angle: Option<f64>,
    pub azimuth: Option<f64>,
    /// sonraki kenar, m; gidiş ile dönüş arasındaki fark, m
    pub length: Option<f64>,
    pub difference: Option<f64>,
    pub at: P2,
    pub z: Option<f64>,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Traverse {
    pub legs: Vec<Leg>,
    pub length: f64,
    /// açı kapanması, cc ya da saniye; sonda bilinen noktaya bakılmadıysa yok
    pub angle: Option<Close>,
    /// enine ve boyuna hata, m; son nokta bilinen değilse yok (açık poligon)
    pub across: Option<Close>,
    pub along: Option<Close>,
    /// koordinat kapanması [fy, fx], m
    pub closing: Option<P2>,
    pub height: Option<Close>,
}

pub fn solve(r: &Reduced, s: &Settings) -> Result<Traverse, Fault> {
    let split = |t: &str| {
        t.split(|c: char| c.is_whitespace() || c == ',' || c == ';').filter(|n| !n.is_empty()).map(str::to_owned).collect::<Vec<_>>()
    };
    let route = split(&s.route);
    if route.len() < 2 {
        return Err(Fault::Short);
    }
    let known = |name: &str| r.index(name).and_then(|i| r.fixed[i]);
    let (first, last) = (&route[0], &route[route.len() - 1]);
    let start = known(first).ok_or(Fault::Start(first.clone()))?;
    let back = split(&s.back).into_iter().next().unwrap_or_default();
    let sight = known(&back).filter(|p| *p != start).ok_or(Fault::Start(back.clone()))?;
    let ahead = split(&s.ahead).into_iter().next();
    let direction = |at: usize, a: usize, b: usize| {
        let of = |t: &crate::solve::Set, p| t.rays.iter().find(|x| x.to == p).and_then(|x| x.dir);
        let v: Vec<f64> = r.sets.iter().filter(|t| t.at == at).filter_map(|t| Some(of(t, b)? - of(t, a)?)).collect();
        (!v.is_empty()).then(|| mean_angle(&v))
    };
    let angle = |at: &str, a: &str, b: &str| {
        let id = (r.index(at), r.index(a), r.index(b));
        let (Some(at_), Some(a), Some(b)) = id else { return Err(Fault::Angle(at.to_owned())) };
        direction(at_, a, b).ok_or(Fault::Angle(at.to_owned()))
    };
    let both = |a: &str, b: &str, f: fn(&crate::solve::Ray) -> Option<f64>| {
        let (a, b) = (r.index(a), r.index(b));
        let one = |x, y| {
            let v: Vec<f64> =
                r.sets.iter().filter(|t| Some(t.at) == x).flat_map(|t| &t.rays).filter(|q| Some(q.to) == y).filter_map(f).collect();
            (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
        };
        (one(a, b), one(b, a))
    };
    // yükseklik farkı dönüşte ters işaretlidir
    let join = |(a, b): (Option<f64>, Option<f64>), sign: f64| match (a, b) {
        (Some(a), Some(b)) => Some(((a + sign * b) / 2.0, Some((a - sign * b).abs()))),
        (Some(a), None) => Some((a, None)),
        (None, Some(b)) => Some((sign * b, None)),
        _ => None,
    };

    let n = route.len();
    // son kırılma açısı yalnız bitiş bakışı varsa
    let end = ahead.as_deref().map(|a| (a, known(a))).and_then(|(a, p)| Some((a, p?))).zip(known(last)).filter(|((_, p), l)| p != l);
    let mut beta = vec![angle(first, &back, &route[1])?];
    for k in 1..n - 1 {
        beta.push(angle(&route[k], &route[k - 1], &route[k + 1])?);
    }
    let mut closing = None;
    if let Some(((name, p), l)) = end {
        beta.push(angle(last, &route[n - 2], name)?);
        let sum: f64 = beta.iter().sum();
        // semt: başlangıç + Σβ + (n−1)·π
        let f = wrap(azimuth(l, p) - (azimuth(start, sight) + sum + (n - 1) as f64 * PI));
        // F_B = 1,5ᶜ·√n
        closing = Some(Close::new(f, 0.015 * GON * (n as f64).sqrt()));
        let share = f / beta.len() as f64;
        beta.iter_mut().for_each(|b| *b += share);
    }
    let mut t = azimuth(start, sight);
    let (mut sides, mut rises) = (vec![], vec![]);
    for k in 0..n - 1 {
        t += beta[k] + if k == 0 { 0.0 } else { PI };
        let (a, b) = (&route[k], &route[k + 1]);
        let (l, d) = join(both(a, b, |x| x.dist), 1.0).ok_or(Fault::Distance(a.clone(), b.clone()))?;
        sides.push((t.rem_euclid(TAU), l, d));
        rises.push(join(both(a, b, |x| x.rise), -1.0).map(|v| v.0));
    }
    let length: f64 = sides.iter().map(|s| s.1).sum();
    let (dy, dx) = sides.iter().fold((0.0, 0.0), |(y, x), s| (y + s.1 * sin(s.0), x + s.1 * cos(s.0)));
    let miss = known(last).map(|c| [c[0] - start[0] - dy, c[1] - start[1] - dx]);
    let direct = hypot(dy, dx);
    let (mut across, mut along) = (None, None);
    // kapalı poligonda (başlangıç = son) enine ve boyuna doğrultu yoktur: kapanmanın büyüklüğü iki sınırla da karşılaştırılır
    if let Some([fy, fx]) = miss {
        let loops = first == last || direct < 1e-3 * length;
        let km = if loops { length } else { direct } / 1000.0;
        let q = if loops { hypot(fy, fx) } else { (fy * dx - fx * dy) / direct };
        let l = if loops { hypot(fy, fx) } else { (fy * dy + fx * dx) / direct };
        across = Some(Close::new(q, 0.05 + 0.15 * km.sqrt()));
        along = Some(Close::new(l, 0.05 + 0.04 * ((n - 1) as f64).sqrt()));
    }
    let level = |name: &str| r.index(name).and_then(|i| r.level[i]);
    let rise: Option<f64> = rises.iter().copied().sum();
    let height = level(first).zip(level(last)).zip(rise).map(|((a, b), d)| b - a - d);
    let unit = s.angle.unit();
    let (mut p, mut z) = (start, level(first));
    let mut legs = vec![];
    for k in 0..n {
        let side = sides.get(k);
        legs.push(Leg {
            name: route[k].clone(),
            angle: beta.get(k).map(|b| b.rem_euclid(TAU) / unit),
            azimuth: side.map(|s| s.0 / unit),
            length: side.map(|s| s.1),
            difference: side.and_then(|s| s.2),
            at: p,
            z,
        });
        let Some(s) = side else { break };
        let share = s.1 / length;
        let [fy, fx] = miss.unwrap_or_default();
        p = [p[0] + s.1 * sin(s.0) + fy * share, p[1] + s.1 * cos(s.0) + fx * share];
        z = z.zip(rises[k]).map(|(z, d)| z + d + height.unwrap_or(0.0) * share);
    }
    // son nokta verilen koordinatındadır; toplama hatası kalmasın
    if let (Some(c), Some(l)) = (known(last), legs.last_mut()) {
        l.at = c;
    }
    Ok(Traverse {
        legs,
        length,
        angle: closing.map(|c| Close { value: c.value / small(s.angle), limit: c.limit / small(s.angle), ok: c.ok }),
        across,
        along,
        closing: miss,
        // geçki kapanması 5 cm/km
        height: height.map(|h| Close::new(h, 0.05 * length / 1000.0)),
    })
}
