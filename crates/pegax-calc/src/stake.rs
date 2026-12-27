//! Aplikasyon tablosu: eksenin ve platform kenarlarının araziye uygulanacak noktaları.

use crate::road::Design;
use crate::station;
use pegax_geom::math::atan2;
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Stake {
    /// yolun başından
    pub s: f64,
    /// ana noktanın adı (`TS`, `SC`, `CC`, `CS`, `ST`; klotoidsiz kurpta `PC`, `PT`); ara noktada boş. Birden çoksa `=` ile ayrılır
    pub name: String,
    pub p: [f64; 2],
    /// proje kotu
    pub z: f64,
    /// semt, grad: kuzeyden saat yönünde
    pub azimuth: f64,
    /// sol ve sağ platform kenarı: koordinat ve kot
    pub edges: [[f64; 3]; 2],
}

/// `step`'in katlarında, ana noktalarda, düşey kurpların uçlarında ve istasyon eşitliklerinde.
pub fn stakes(d: &Design, step: f64) -> Vec<Stake> {
    let a = &d.alignment;
    let mut named: Vec<(f64, &str)> = vec![];
    for c in &a.curves {
        let ends = |l: f64, spiral: [&'static str; 2], plain: &'static str, s: [f64; 2]| {
            if l > 0.0 {
                vec![(s[0], spiral[0]), (s[1], spiral[1])]
            } else {
                vec![(s[0], plain)]
            }
        };
        named.extend(ends(c.ls, ["TS", "SC"], "PC", [c.ts, c.sc]));
        if c.compound() {
            named.extend(ends(c.lm, ["CS", "SC"], "CC", [c.m1, c.m2]));
        }
        named.extend(ends(c.ls2, ["CS", "ST"], "PT", [c.cs, c.st]));
    }
    let last = d.profile.pvis.len() - 1;
    named.extend((1..last).filter(|i| d.profile.pvis[*i].l.is_some_and(|l| l > 0.0)).flat_map(|i| {
        let [s0, s1] = d.profile.curve_ends(i);
        [(s0, "PVC"), (s1, "PVT")]
    }));
    let mut all: Vec<(f64, &str)> = a.main_points().into_iter().map(|s| (s, "")).chain(named).collect();
    all.extend(station::multiples(&d.regions(), step.max(0.1).max(a.length / 20_000.0)).map(|m| (m.1, "")));
    all.extend(d.equations.iter().map(|e| (e.at, "")));
    all.retain(|s| (-1e-6..=a.length + 1e-6).contains(&s.0));
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<Stake> = vec![];
    for (s, name) in all {
        match out.last_mut() {
            // aynı yer (mm)
            Some(l) if s - l.s < 1e-3 => {
                if !name.is_empty() {
                    l.name = if l.name.is_empty() { name.to_owned() } else { format!("{}={name}", l.name) };
                }
            }
            _ => {
                let (at, z) = (a.at(s), d.profile.z(s));
                let edges = d.sides(s);
                let edge = |i: usize| {
                    let w = d.half_width(&edges[i]);
                    let [x, y] = at.aside(if i == 0 { -w } else { w });
                    [x, y, z + edges[i].slope * (w - edges[i].median)]
                };
                let g = atan2(at.u[0], at.u[1]) * 200.0 / std::f64::consts::PI;
                out.push(Stake {
                    s,
                    name: name.to_owned(),
                    p: at.p,
                    z,
                    azimuth: if g < 0.0 { g + 400.0 } else { g },
                    edges: [edge(0), edge(1)],
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alignment::Pi;
    use crate::profile::Pvi;
    use crate::road::Road;

    /// Dik dönüş, R = 100, klotoidsiz: PC 100'de, PT 100 + 50π'de; semt 100 → 0 grad (doğudan kuzeye). Kenarlar 5 m yanda, %2 aşağıda.
    #[test]
    fn right_angle_by_hand() {
        let pi = |x, y| Pi { x, y, r: Some(100.0), ls: Some(0.0), ..Default::default() };
        let r = Road {
            pis: vec![pi(0.0, 0.0), pi(200.0, 0.0), pi(200.0, 200.0)],
            pvis: [(0.0, 10.0), (300.0, 13.0)].map(|p| Pvi { s: p.0, z: p.1, l: None, ..Default::default() }).into(),
            lanes: Some(4.0),
            shoulder: Some(1.0),
            superelevation: false,
            widening: false,
            ..Default::default()
        };
        let v = stakes(&Design::new(&r, |_| vec![]).unwrap(), 50.0);
        let end = 100.0 + 50.0 * std::f64::consts::PI;
        let names: Vec<_> = v.iter().filter(|s| !s.name.is_empty()).map(|s| (s.name.as_str(), s.s)).collect();
        assert_eq!(names[0], ("PC", 100.0));
        assert!(names[1].0 == "PT" && (names[1].1 - end).abs() < 1e-9 && names.len() == 2);
        // 0, 50, 100=PC, 150, 200, 250, PT, 300, 350, son
        assert_eq!(v.len(), 10);
        assert!((v[1].azimuth - 100.0).abs() < 1e-9 && (v[7].azimuth.min(400.0 - v[7].azimuth)).abs() < 1e-9);
        // yayda 50 m: 0,5 radyan
        let (sin, cos) = 0.5f64.sin_cos();
        assert!((v[3].p[0] - (100.0 + 100.0 * sin)).abs() < 1e-9 && (v[3].p[1] - (100.0 - 100.0 * cos)).abs() < 1e-9);
        assert!((v[3].azimuth - (100.0 - 100.0 / std::f64::consts::PI)).abs() < 1e-9);
        let near = |a: [f64; 3], b: [f64; 3]| assert!(a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9), "{a:?} {b:?}");
        near(v[1].edges[0], [50.0, 5.0, 10.4]);
        near(v[1].edges[1], [50.0, -5.0, 10.4]);
    }
}
