//! Yolun arazi grafındaki sonuçları ve arayüze giden biçimleri. Hesap `pegax-calc`'tadır.

use pegax_calc::alignment::{Alignment, Curve, Problem};
use pegax_calc::check::{self, Issue};
use pegax_calc::earthwork::{self, CrossSection, End, Table};
use pegax_calc::profile::Pvi;
use pegax_calc::road::{Design, Road, Used};
use pegax_tin::{analysis, Tin};
use serde::Serialize;

/// Eksen boyunca zemin: (istasyon, kot), yüzey dışı NaN ile ayrılır. Kurpta kirişlerden okunur (sapma ≤ 1 cm).
pub(crate) fn ground(a: &Alignment, t: &Tin) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = vec![];
    for w in a.stations(0.01).windows(2) {
        let (p, q) = (a.at(w[0]).p, a.at(w[1]).p);
        let chord = pegax_geom::math::hypot(q[0] - p[0], q[1] - p[1]).max(1e-12);
        let mut line = analysis::ground_line(t, p, q);
        // kirişin yüzeysiz başı ve sonu
        let (first, last) = (line.first().map_or(chord, |g| g[0]), line.last().map_or(chord, |g| g[0]));
        if first > 1e-6 {
            line.insert(0, [first / 2.0, f64::NAN]);
        }
        if chord - last > 1e-6 {
            line.push([(last + chord) / 2.0, f64::NAN]);
        }
        out.extend(line.iter().map(|g| [w[0] + (w[1] - w[0]) * g[0] / chord, g[1]]));
    }
    out.dedup_by(|b, a| b[0] - a[0] < 1e-6 && (b[1] - a[1]).abs() < 1e-6);
    out
}

/// Yol boyunca hesaplananlar.
#[derive(Debug, PartialEq)]
pub struct Works {
    /// yolun başındaki istasyon; ötekiler baştan ölçülür, [`encode`] ekler
    pub start: f64,
    pub table: Table,
    pub issues: Vec<Issue>,
    /// boy kesit: istasyon, zemin (yüzey dışında NaN), kırmızı çizgi
    pub profile: Vec<[f64; 3]>,
    /// eksen, sol ve sağ platform kenarı (x, y, kot)
    pub lines: [Vec<[f64; 3]>; 3],
    /// sol ve sağ şev uçları; şevin açık kaldığı yerde NaN
    pub toes: [Vec<[f64; 3]>; 2],
}

impl Works {
    pub(crate) fn new(d: &Design, t: &Tin) -> Works {
        let a = &d.alignment;
        // düşey kurplar düzgün görünsün diye kırmızı çizgi ~400 noktada ve kurp uçlarında da örneklenir
        let mut profile: Vec<[f64; 3]> = ground(a, t).into_iter().map(|g| [g[0], g[1], d.profile.z(g[0])]).collect();
        let mut extra: Vec<f64> = (0..=400).map(|i| a.length * i as f64 / 400.0).collect();
        extra.extend((1..d.profile.pvis.len() - 1).flat_map(|i| d.profile.curve_ends(i)).filter(|s| *s > 0.0 && *s < a.length));
        let read = |s: f64| {
            let i = profile.partition_point(|p| p[0] <= s);
            match (i.checked_sub(1).map(|j| profile[j]), profile.get(i)) {
                (Some(p), _) if p[0] == s => p[1],
                (Some(p), Some(q)) => p[1] + (q[1] - p[1]) * (s - p[0]) / (q[0] - p[0]),
                _ => f64::NAN,
            }
        };
        let extra: Vec<[f64; 3]> = extra.into_iter().map(|s| [s, read(s), d.profile.z(s)]).collect();
        profile.extend(extra);
        profile.sort_by(|p, q| p[0].total_cmp(&q[0]));

        let mut lines = [vec![], vec![], vec![]];
        let mut stations = a.stations(0.01);
        let step = (a.length / 20_000.0).max(5.0);
        stations.extend((0..=(a.length / step) as usize).map(|i| i as f64 * step));
        stations.sort_by(f64::total_cmp);
        stations.dedup_by(|b, a| *b - *a < 1e-6);
        for s in stations {
            let (at, z, sides) = (a.at(s), d.profile.z(s), d.sides(s));
            lines[0].push([at.p[0], at.p[1], z]);
            for (i, q) in sides.iter().enumerate() {
                let w = d.half_width(q);
                let p = at.aside(if i == 0 { -w } else { w });
                lines[i + 1].push([p[0], p[1], z + q.slope * (w - d.used.median)]);
            }
        }
        let table = earthwork::table(d, t);
        let toe = |i: usize| {
            let at = |r: &earthwork::Row| {
                let p = a.at(r.s).aside(r.toes[i]);
                [p[0], p[1], t.z_at(p[0], p[1])]
            };
            table.rows.iter().map(at).collect::<Vec<_>>()
        };
        Works { start: d.start, toes: [toe(0), toe(1)], table, issues: check::check(d), profile, lines }
    }
}

/// İstasyonlar kesintisizdir: `Road::start` eklenmiş, istasyon eşitliği uygulanmamış (arayüz yazarken uygular).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadReport {
    pub used: Used,
    /// yol neden kurulamadı; doluysa ötekiler boş
    pub problems: Vec<Problem>,
    pub length: f64,
    pub curves: Vec<Curve>,
    /// kullanılan düşey some noktaları, sıralı
    pub pvis: Vec<Pvi>,
    pub issues: Vec<Issue>,
    pub cut: f64,
    pub fill: f64,
    /// sıyrılan bitkisel toprak
    pub strip: f64,
    /// kazı − katsayı × dolgu
    pub balance: f64,
    pub sections: usize,
    /// şevi zeminle buluşmayan; platformunun altında zemin eksik olan kesit sayısı
    pub open: usize,
    pub missing: usize,
    pub cross: Option<Cross>,
}

/// Seçili en kesit.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Cross {
    pub s: f64,
    pub cut: f64,
    pub fill: f64,
    pub strip: f64,
    pub ends: [End; 2],
}

impl RoadReport {
    pub(crate) fn new(r: &Road, d: &Result<Design, Vec<Problem>>, w: Option<&Works>, c: Option<&CrossSection>) -> RoadReport {
        let table = w.map(|w| &w.table);
        let d_ok = d.as_ref().ok();
        let start = d_ok.map_or(0.0, |d| d.start);
        RoadReport {
            used: Used::new(r),
            problems: d.as_ref().err().cloned().unwrap_or_default(),
            length: d_ok.map_or(0.0, |d| d.alignment.length),
            curves: d_ok.map_or(vec![], |d| d.alignment.curves.iter().map(|c| c.shifted(start)).collect()),
            pvis: d_ok.map_or(vec![], |d| d.profile.pvis.iter().map(|p| Pvi { s: p.s + start, ..*p }).collect()),
            issues: w.map_or(vec![], |w| w.issues.iter().map(|i| Issue { s0: i.s0 + start, s1: i.s1 + start, ..i.clone() }).collect()),
            cut: table.map_or(0.0, |t| t.cut),
            fill: table.map_or(0.0, |t| t.fill),
            strip: table.map_or(0.0, |t| t.strip),
            balance: table.and_then(|t| t.rows.last()).map_or(0.0, |r| r.mass),
            sections: table.map_or(0, |t| t.rows.len()),
            open: table.map_or(0, |t| t.open),
            missing: table.map_or(0, |t| t.missing),
            cross: c.map(|c| Cross { s: c.s + start, cut: c.area.cut, fill: c.area.fill, strip: c.area.strip, ends: c.ends }),
        }
    }
}

/// Arayüze giden ikili biçim, küçük-uçlu f64: art arda diziler, her biri önce uzunluğuyla. Sıra: eksen, sol ve sağ kenar, sol ve
/// sağ şev ucu (x, y…); boy kesit (istasyon…), zemin…, kırmızı çizgi…; kübaj satırları ([`ROW`] sayı); en kesit zemini ve tasarımı
/// (uzaklık, kot…). Yol yoksa bütün diziler boş. Okuyan: `app/src/ui/api.ts` › `terrainRoad`.
pub fn encode(w: Option<&Works>, c: Option<&CrossSection>) -> Vec<u8> {
    let mut out = vec![];
    let mut add = |v: Vec<f64>| {
        out.extend((v.len() as f64).to_le_bytes());
        out.extend(v.iter().flat_map(|v| v.to_le_bytes()));
    };
    let plan = |l: &Vec<[f64; 3]>| l.iter().flat_map(|p| [p[0], p[1]]).collect();
    for l in 0..5 {
        add(w.map_or(vec![], |w| plan(w.lines.iter().chain(&w.toes).nth(l).expect("beş çizgi"))));
    }
    let start = w.map_or(0.0, |w| w.start);
    for k in 0..3 {
        let base = if k == 0 { start } else { 0.0 };
        add(w.map_or(vec![], |w| w.profile.iter().map(|p| p[k] + base).collect()));
    }
    add(w.map_or(vec![], |w| w.table.rows.iter().flat_map(|r| row(r, start)).collect()));
    add(c.map_or(vec![], |c| c.ground.concat()));
    add(c.map_or(vec![], |c| c.design.concat()));
    out
}

/// Satırdaki sayılar: istasyon, zemin, kırmızı kot, kazı ve dolgu alanı, kazı ve dolgu hacmi, kütle, sıyırma alanı ve hacmi.
pub const ROW: usize = 10;
fn row(r: &earthwork::Row, start: f64) -> [f64; ROW] {
    [r.s + start, r.ground, r.z, r.cut, r.fill, r.cut_volume, r.fill_volume, r.mass, r.strip, r.strip_volume]
}

#[cfg(test)]
mod tests {
    use super::*;
    use pegax_calc::alignment::Pi;
    use pegax_tin::Builder;

    /// Kurbun ortası iki yüzey parçası arasındaki boşlukta: boy kesit boşluğu düz çizgiyle doldurmaz.
    #[test]
    fn gap_across_a_curve_stays_a_gap() {
        let mut b = Builder::default();
        for (x0, x1, y0, y1) in [(-10.0, 80.0, -50.0, 50.0), (120.0, 250.0, 60.0, 200.0)] {
            b.add([[x0, y0, 5.0], [x1, y0, 5.0], [x1, y1, 5.0]], 0).unwrap();
            b.add([[x0, y0, 5.0], [x1, y1, 5.0], [x0, y1, 5.0]], 0).unwrap();
        }
        let t = Tin::new(b.build().unwrap());
        let pi = |x, y, r| Pi { x, y, r, ls: Some(0.0), ls2: None, ..Default::default() };
        let a = Alignment::new(&[pi(0.0, 0.0, None), pi(150.0, 0.0, Some(80.0)), pi(150.0, 150.0, None)], || 0.0, |_| 0.0).unwrap();
        let g = ground(&a, &t);
        assert!(g.windows(2).all(|w| w[1][0] >= w[0][0]));
        for i in 1..500 {
            let s = a.length * (i as f64 + 0.3) / 500.0;
            let k = g.partition_point(|p| p[0] <= s);
            let got = if k == 0 || k == g.len() { f64::NAN } else { (g[k - 1][1] + g[k][1]) / 2.0 };
            let p = a.at(s).p;
            // kiriş ile yay arasındaki santimetreler parça kenarında farklı düşebilir
            let near = [-0.1, 0.1].map(|d| a.at(s + d).p).map(|p| t.z_at(p[0], p[1]).is_nan());
            if near[0] == near[1] {
                assert_eq!(got.is_nan(), t.z_at(p[0], p[1]).is_nan(), "{s}");
            }
        }
    }
}
