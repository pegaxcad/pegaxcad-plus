//! Basınçlı şebeke: düğüm yükleri ve boru debileri birlikte çözülür (Todini ve Pilati'nin gradyan yöntemi).

use crate::flow::G;
use crate::sparse::Solver;
use pegax_geom::math::{ln, pow};
use std::f64::consts::PI;

/// Sürtünme kaybı bağıntısı; pürüzlülük birincisinde C katsayısı, ikincisinde m.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Law {
    HazenWilliams,
    DarcyWeisbach,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    Pipe {
        length: f64,
        d: f64,
        rough: f64,
        /// yersel kayıp katsayılarının toplamı
        minor: f64,
    },
    /// `a`'dan `b`'ye basar. Tek çalışma noktası (m³/s, m) verilir: kapalı vanada yük 4/3, en büyük debi 2 katıdır.
    Pump { q: f64, head: f64 },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pipe {
    pub a: usize,
    pub b: usize,
    pub link: Link,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Node {
    /// çekilen debi, m³/s; depoda yok sayılır
    pub demand: f64,
    /// deponun su kotu
    pub fixed: Option<f64>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// a'dan b'ye, m³/s
    pub q: Vec<f64>,
    /// piyezometre kotu, m
    pub head: Vec<f64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// düğüm hiçbir depoya bağlı değil
    Unsupplied(usize),
    Invalid,
    Diverged,
}

/// Suyun 20 °C'deki kinematik viskozitesi, m²/s.
pub const VISCOSITY: f64 = 1.004e-6;

/// Darcy–Weisbach katsayısı: laminerde 64/Re, türbülanslıda Swamee–Jain, arada Dunlop'un üçüncü derece geçişi.
pub fn friction(re: f64, relative: f64) -> f64 {
    let f = |re: f64| 0.25 / pow(ln(relative / 3.7 + 5.74 / pow(re, 0.9)) / std::f64::consts::LN_10, 2.0);
    if re < 2000.0 {
        64.0 / re
    } else if re >= 4000.0 {
        f(re)
    } else {
        let y2 = relative / 3.7 + 5.74 / pow(re, 0.9);
        let y3 = -0.868_588_963_807 * ln(relative / 3.7 + 5.74 / pow(4000.0, 0.9));
        let fa = 1.0 / (y3 * y3);
        let fb = fa * (2.0 - 0.005_142_15 / (y2 * y3));
        let r = re / 2000.0;
        let (x1, x2) = (7.0 * fa - fb, 0.128 - 17.0 * fa + 2.5 * fb);
        let (x3, x4) = (-0.128 + 13.0 * fa - 2.0 * fb, r * (0.032 - 3.0 * fa + 0.5 * fb));
        x1 + r * (x2 + r * (x3 + x4))
    }
}

impl Link {
    fn valid(&self) -> bool {
        match *self {
            Link::Pipe { length, d, rough, minor } => [length, d, rough].iter().all(|v| *v > 0.0 && v.is_finite()) && minor >= 0.0,
            Link::Pump { q, head } => [q, head].iter().all(|v| *v > 0.0 && v.is_finite()),
        }
    }
    /// Yük kaybı ve debiye göre türevi.
    pub fn loss(&self, law: Law, q: f64) -> [f64; 2] {
        // sıfır debide türev sıfırlanmasın, m/(m³/s)
        const FLAT: f64 = 1e-4;
        match *self {
            Link::Pipe { length, d, rough, minor } => {
                let (area, a) = (PI * d * d / 4.0, q.abs());
                let k = minor / (2.0 * G * area * area);
                let [h, g] = match law {
                    Law::HazenWilliams => {
                        let r = 10.667 * length / (pow(rough, 1.852) * pow(d, 4.871));
                        [r * pow(a, 1.852), 1.852 * r * pow(a, 0.852)]
                    }
                    Law::DarcyWeisbach => {
                        let h = |q: f64| {
                            let re = q / area * d / VISCOSITY;
                            // laminerde doğrusal: 0/0 olmasın
                            let fv = if re < 2000.0 { 64.0 * VISCOSITY / d } else { friction(re, rough / d) * q / area };
                            fv * length / d * (q / area) / (2.0 * G)
                        };
                        let e = (a * 1e-6).max(1e-12);
                        [h(a), (h(a + e) - h((a - e).max(0.0))) / (a + e - (a - e).max(0.0))]
                    }
                };
                [(h + k * a * a).copysign(q), (g + 2.0 * k * a).max(FLAT)]
            }
            // geri akamaz: ters debiye çok büyük direnç
            Link::Pump { q: _, head } if q < 0.0 => [1e6 * q - 4.0 / 3.0 * head, 1e6],
            Link::Pump { q: q0, head } => {
                let c = head / (3.0 * q0 * q0);
                [c * q * q - 4.0 / 3.0 * head, (2.0 * c * q).max(FLAT)]
            }
        }
    }
}

pub fn solve(nodes: &[Node], pipes: &[Pipe], law: Law) -> Result<State, Fault> {
    let n = nodes.len();
    let good = pipes.iter().all(|p| p.a < n && p.b < n && p.a != p.b && p.link.valid())
        && nodes.iter().all(|n| n.demand.is_finite() && n.fixed.is_none_or(f64::is_finite));
    if !good {
        return Err(Fault::Invalid);
    }
    if let Some(i) = unsupplied(nodes, pipes) {
        return Err(Fault::Unsupplied(i));
    }
    // bilinmeyen yükler
    let mut index = vec![usize::MAX; n];
    let free: Vec<usize> = (0..n).filter(|i| nodes[*i].fixed.is_none()).collect();
    free.iter().enumerate().for_each(|(k, i)| index[*i] = k);
    let inner = |p: &Pipe| (index[p.a] != usize::MAX && index[p.b] != usize::MAX).then(|| [index[p.a], index[p.b]]);
    let solver = Solver::new(free.len(), pipes.iter().filter_map(inner));
    let mut head: Vec<f64> = nodes.iter().map(|n| n.fixed.unwrap_or(0.0)).collect();
    // ilk debi: borularda 0,3 m/s, pompada çalışma noktası
    let start = |p: &Pipe| match p.link {
        Link::Pipe { d, .. } => 0.3 * PI * d * d / 4.0,
        Link::Pump { q, .. } => q,
    };
    let mut q: Vec<f64> = pipes.iter().map(start).collect();
    let (mut last, mut step) = (f64::MAX, 1.0);
    for _ in 0..200 {
        let (mut diagonal, mut b) = (vec![0.0; free.len()], free.iter().map(|i| -nodes[*i].demand).collect::<Vec<_>>());
        let k: Vec<[f64; 2]> = pipes.iter().zip(&q).map(|(p, q)| p.link.loss(law, *q)).collect();
        for ((p, q), [h, g]) in pipes.iter().zip(&q).zip(&k) {
            // doğrusallaştırılmış debi: q − h/g + (Ha − Hb)/g
            let rest = q - h / g;
            for (own, other, sign) in [(p.a, p.b, -1.0), (p.b, p.a, 1.0)] {
                if index[own] != usize::MAX {
                    diagonal[index[own]] += 1.0 / g;
                    b[index[own]] += sign * rest + nodes[other].fixed.map_or(0.0, |h| h / g);
                }
            }
        }
        let off = pipes.iter().zip(&k).filter_map(|(p, k)| inner(p).map(|[a, b]| (a, b, -1.0 / k[1])));
        let x = solver.solve(&diagonal, off, &b).ok_or(Fault::Diverged)?;
        free.iter().zip(&x).for_each(|(i, h)| head[*i] = *h);
        let (mut change, mut sum) = (0.0, 0.0);
        for ((p, q), [h, g]) in pipes.iter().zip(&mut q).zip(&k) {
            let d = (head[p.a] - head[p.b] - h) / g;
            change += d.abs();
            *q += step * d;
            sum += q.abs();
        }
        if !change.is_finite() {
            return Err(Fault::Diverged);
        }
        if change <= 1e-10 * sum.max(1e-6) && step == 1.0 {
            return Ok(State { q, head });
        }
        // salınıma girerse yarım adım
        step = if change > 0.7 * last && last < f64::MAX { 0.5 } else { 1.0 };
        last = change;
    }
    // laminer–türbülanslı sınırında son bit salınımı: denge sağlanıyorsa sonuç geçerlidir
    let off = pipes.iter().zip(&q).any(|(p, q)| {
        let [h, _] = p.link.loss(law, *q);
        (head[p.a] - head[p.b] - h).abs() > 1e-4
    });
    if off {
        return Err(Fault::Diverged);
    }
    Ok(State { q, head })
}
fn unsupplied(nodes: &[Node], pipes: &[Pipe]) -> Option<usize> {
    let mut near = vec![vec![]; nodes.len()];
    for p in pipes {
        near[p.a].push(p.b);
        near[p.b].push(p.a);
    }
    let mut seen: Vec<bool> = nodes.iter().map(|n| n.fixed.is_some()).collect();
    let mut stack: Vec<usize> = (0..nodes.len()).filter(|i| seen[*i]).collect();
    while let Some(i) = stack.pop() {
        for &j in &near[i] {
            if !std::mem::replace(&mut seen[j], true) {
                stack.push(j);
            }
        }
    }
    seen.iter().position(|s| !s)
}

/// Hız, m/s.
pub fn velocity(q: f64, d: f64) -> f64 {
    q.abs() / (PI * d * d / 4.0)
}

/// Çap önerisi: hız `most`'u (m/s) geçmeyecek, düğümlerdeki basınç `need`'in (m) altına düşmeyecek kadar büyütülür. En kısa zamanda en
/// çok yük kazandıran boru (birim boy kaybı en büyük olan) büyütülür; en ucuz çözüm olduğu ileri sürülmez.
/// `choose`: çapı seçilecek borular; ötekilerin çapı korunur. `sizes` artan sıradadır.
pub fn design(
    nodes: &[Node],
    ground: &[f64],
    pipes: &[Pipe],
    law: Law,
    choose: &[bool],
    sizes: &[f64],
    [most, need]: [f64; 2],
) -> Result<(Vec<Pipe>, State), Fault> {
    let mut pipes = pipes.to_vec();
    let bore = |p: &Pipe| if let Link::Pipe { d, .. } = p.link { d } else { f64::INFINITY };
    let smallest = *sizes.first().ok_or(Fault::Invalid)?;
    for (p, _) in pipes.iter_mut().zip(choose).filter(|p| *p.1) {
        if let Link::Pipe { d, .. } = &mut p.link {
            *d = smallest;
        }
    }
    loop {
        let s = solve(nodes, &pipes, law)?;
        let can = |i: usize| choose[i] && sizes.last().is_some_and(|m| bore(&pipes[i]) < *m);
        let mut grow: Vec<usize> = (0..pipes.len()).filter(|i| can(*i) && velocity(s.q[*i], bore(&pipes[*i])) > most).collect();
        if grow.is_empty() {
            // basıncı yetmeyen düğümden depoya, akışa ters
            let low = |i: &usize| nodes[*i].fixed.is_none() && s.head[*i] - ground[*i] < need;
            let mut into = vec![vec![]; nodes.len()];
            for (k, p) in pipes.iter().enumerate() {
                into[if s.q[k] >= 0.0 { p.b } else { p.a }].push(k);
            }
            let mut stack: Vec<usize> = (0..nodes.len()).filter(low).collect();
            let (mut seen, mut on) = (vec![false; nodes.len()], vec![]);
            stack.iter().for_each(|i| seen[*i] = true);
            while let Some(i) = stack.pop() {
                for &k in &into[i] {
                    on.push(k);
                    let from = if s.q[k] >= 0.0 { pipes[k].a } else { pipes[k].b };
                    if !std::mem::replace(&mut seen[from], true) {
                        stack.push(from);
                    }
                }
            }
            let unit = |k: usize| match pipes[k].link {
                Link::Pipe { length, .. } => pipes[k].link.loss(law, s.q[k])[0].abs() / length,
                Link::Pump { .. } => 0.0,
            };
            on.retain(|k| can(*k) && unit(*k) > 1e-7);
            on.sort_by(|a, b| unit(*b).total_cmp(&unit(*a)));
            on.truncate((pipes.len() / 50).max(1));
            grow = on;
        }
        if grow.is_empty() {
            return Ok((pipes, s));
        }
        for i in grow {
            if let Link::Pipe { d, .. } = &mut pipes[i].link {
                *d = sizes.iter().copied().find(|v| *v > *d).unwrap_or(*d);
            }
        }
    }
}
