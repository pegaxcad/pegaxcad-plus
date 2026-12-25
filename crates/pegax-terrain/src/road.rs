//! Yolun arazi grafındaki sonuçları ve arayüze giden biçimleri. Hesap `pegax-calc`'tadır.

use pegax_calc::alignment::{Alignment, Curve, Problem};
use pegax_calc::check::{self, Issue, Passed};
use pegax_calc::earthwork::{self, CrossSection, End, Table};
use pegax_calc::pavement::{self, Pavement};
use pegax_calc::profile::Pvi;
use pegax_calc::road::{taper, Design, Road, Used};
use pegax_calc::sight::{self, Sight};
use pegax_tin::{analysis, Tin};
use serde::Serialize;
use std::collections::BTreeMap;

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
    pub passed: Vec<Passed>,
    /// boy kesit: istasyon, zemin (yüzey dışında NaN), kırmızı çizgi
    pub profile: Vec<[f64; 3]>,
    /// eksen, sol ve sağ platform kenarı (x, y, kot)
    pub lines: [Vec<[f64; 3]>; 3],
    /// `lines` noktalarının yolun başından uzaklığı
    pub at: Vec<f64>,
    /// [`Design::crossfalls`]
    pub crossfalls: Vec<[f64; 3]>,
    /// kübaj satırlarında sol kenar, sol şev ucu, sağ kenar, sağ şev ucu (x, y); açık şevde uç NaN
    pub slopes: Vec<[[f64; 2]; 4]>,
    /// sol ve sağ şev uçları; şevin açık kaldığı yerde NaN
    pub toes: [Vec<[f64; 3]>; 2],
    /// palyelerin iç ve dış kenarları (x, y, kot)
    pub benches: Vec<Vec<[f64; 3]>>,
    pub sight: Sight,
    pub pavement: Pavement,
}

/// Aynı yandaki, aynı sıradaki palyenin kenarları art arda kesitlerde birleştirilir. Palyenin olmadığı ya da şevin kazıdan dolguya
/// döndüğü kesitte çizgi biter; tek kesitte görülen palyenin çizgisi olmaz.
fn bench_lines(a: &Alignment, t: &Table) -> Vec<Vec<[f64; 3]>> {
    let mut out: Vec<Vec<[f64; 3]>> = vec![];
    // (yan, sıra, kazı, dış kenar) → son satır, çizgi
    let mut last = BTreeMap::new();
    for &(row, side, k, b) in &t.benches {
        let at = a.at(t.rows[row].s);
        for (outer, p) in [Some(b.near), b.far].into_iter().enumerate() {
            let Some(p) = p else { continue };
            let [x, y] = at.aside(p[0]);
            let key = (side, k, b.cut, outer);
            let line = match last.get(&key) {
                Some(&(r, line)) if r + 1 == row => line,
                _ => {
                    out.push(vec![]);
                    out.len() - 1
                }
            };
            out[line].push([x, y, p[1]]);
            last.insert(key, (row, line));
        }
    }
    out.retain(|l| l.len() > 1);
    out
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
        for &s in &stations {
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
        let built = sight::Built::new(d, t);
        let sight = sight::sight(&built, &built.driver());
        let mut issues = check::check(d);
        issues.extend(sight::issues(&sight, a.length));
        let passed = check::passed(d, &issues);
        check::sort(&mut issues);
        let slopes = |r: &earthwork::Row| [r.edges[0], r.toes[0], r.edges[1], r.toes[1]].map(|x| a.at(r.s).aside(x));
        Works {
            start: d.start,
            passed,
            at: stations,
            crossfalls: d.crossfalls(),
            slopes: table.rows.iter().map(slopes).collect(),
            toes: [toe(0), toe(1)],
            benches: bench_lines(a, &table),
            table,
            issues,
            profile,
            lines,
            sight,
            pavement: pavement::pavement(d),
        }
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
    /// `curves` sırasıyla iki dairenin deveri, % ([`Design::curve_rates`])
    pub rates: Vec<[f64; 2]>,
    /// kullanılan düşey some noktaları, sıralı
    pub pvis: Vec<Pvi>,
    pub issues: Vec<Issue>,
    /// çiğnenmeyen ana koşullar
    pub passed: Vec<Passed>,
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
    /// geçiş görüşü olan yerlerin yüzdesi; bölünmüş yolda yok
    pub passing: Option<f64>,
    pub cross: Option<Cross>,
    pub pavement: Pavement,
    /// `Road::lane_changes` sırasıyla, boş kamanın yerine kullanılan boy
    pub tapers: Vec<f64>,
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
            rates: d_ok.map_or(vec![], Design::curve_rates),
            pvis: d_ok.map_or(vec![], |d| d.profile.pvis.iter().map(|p| Pvi { s: p.s + start, ..*p }).collect()),
            issues: w.map_or(vec![], |w| w.issues.iter().map(|i| Issue { s0: i.s0 + start, s1: i.s1 + start, ..i.clone() }).collect()),
            passed: w.map_or(vec![], |w| w.passed.clone()),
            cut: table.map_or(0.0, |t| t.cut),
            fill: table.map_or(0.0, |t| t.fill),
            strip: table.map_or(0.0, |t| t.strip),
            balance: table.and_then(|t| t.rows.last()).map_or(0.0, |r| r.mass),
            sections: table.map_or(0, |t| t.rows.len()),
            open: table.map_or(0, |t| t.open),
            missing: table.map_or(0, |t| t.missing),
            passing: w.map(|w| w.sight.passing).filter(|p| !p.is_nan()),
            cross: c.map(|c| Cross { s: c.s + start, cut: c.area.cut, fill: c.area.fill, strip: c.area.strip, ends: c.ends }),
            pavement: w.map_or_else(Pavement::default, |w| w.pavement.clone()),
            tapers: r.lane_changes.iter().map(|c| taper(Used::new(r).speed, c.width[0].abs().max(c.width[1].abs()))).collect(),
        }
    }
}

/// Arayüze giden ikili biçim, küçük-uçlu f64: art arda diziler, her biri önce uzunluğuyla. Sıra: eksen, sol ve sağ kenar, sol ve
/// sağ şev ucu (x, y…); boy kesit (istasyon…), zemin…, kırmızı çizgi…; kübaj satırları ([`ROW`] sayı); en kesit zemini ve tasarımı
/// (uzaklık, kot…); palye çizgileri (x, y…; her çizgiden sonra NaN, NaN); görüş satırları (istasyon, ileri ve geri görülen, ileri
/// ve geri gereken mesafe); en kesitin sıyrılmış zemini (uzaklık, kot…); eksen noktalarının istasyonu;
/// dever diyagramı (istasyon, sol ve sağ yanın dışarı eğimi…); kübaj satırlarının şevleri ([`Works::slopes`]; sol ve sağ sonunun
/// türü: 1 kazı, −1 dolgu, 0 açık; satır başına 10 sayı). Yol yoksa bütün diziler boş. Okuyan: `app/src/ui/api.ts` › `terrainRoad`.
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
    let line = |l: &Vec<[f64; 3]>| l.iter().flat_map(|p| [p[0], p[1]]).chain([f64::NAN; 2]).collect::<Vec<_>>();
    add(w.map_or(vec![], |w| w.benches.iter().flat_map(line).collect()));
    add(w.map_or(vec![], |w| {
        let q = &w.sight;
        let rows = q.s.iter().zip(&q.available).zip(&q.needed);
        rows.flat_map(|((s, a), n)| [s + start, a[0], a[1], n[0], n[1]]).collect()
    }));
    add(c.map_or(vec![], |c| c.stripped.concat()));
    add(w.map_or(vec![], |w| w.at.iter().map(|s| s + start).collect()));
    add(w.map_or(vec![], |w| w.crossfalls.iter().flat_map(|c| [c[0] + start, c[1], c[2]]).collect()));
    let kind = |e: End| match e {
        End::Cut => 1.0,
        End::Fill => -1.0,
        End::Open => 0.0,
    };
    add(w.map_or(vec![], |w| {
        w.slopes.iter().zip(&w.table.rows).flat_map(|(p, r)| p.concat().into_iter().chain(r.ends.map(kind))).collect()
    }));
    out
}

/// Tek en kesit: zemin, tasarım ve sıyrılmış zemin (uzaklık, kot…), her biri önce uzunluğuyla. Okuyan: `api.ts` › `terrainCross`.
pub fn encode_cross(c: Option<&CrossSection>) -> Vec<u8> {
    let lines = c.map_or([vec![], vec![], vec![]], |c| [c.ground.concat(), c.design.concat(), c.stripped.concat()]);
    lines.iter().flat_map(|v| [&[v.len() as f64][..], v].concat()).flat_map(f64::to_le_bytes).collect()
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

    /// Zemin yol boyunca kabarır: ikinci palye yalnız ortadaki kesitlerde vardır; düşen zeminde kazı çizgisi dolguya bağlanmaz.
    #[test]
    fn bench_lines_end_where_the_bench_ends() {
        let mut b = Builder::default();
        let z = [40.0, 60.0, 40.0];
        for i in 0..2 {
            let (x0, x1) = (-100.0 + 200.0 * i as f64, 100.0 + 200.0 * i as f64);
            let p = |x: f64, y: f64, k: usize| [x, y, z[k]];
            b.add([p(x0, -200.0, i), p(x1, -200.0, i + 1), p(x1, 200.0, i + 1)], 0).unwrap();
            b.add([p(x0, -200.0, i), p(x1, 200.0, i + 1), p(x0, 200.0, i)], 0).unwrap();
        }
        let t = Tin::new(b.build().unwrap());
        // zemin eksende 50 + x/10 (x < 100), sonra iner; yol 50'de
        let pi = |x| Pi { x, y: 0.0, r: None, ..Default::default() };
        let r = Road {
            pis: vec![pi(-50.0), pi(250.0)],
            pvis: [0.0, 300.0].map(|s| Pvi { s, z: 50.0, ..Default::default() }).to_vec(),
            ditch_depth: Some(0.0),
            cut_bench_height: Some(3.0),
            cut_bench_width: Some(2.0),
            fill_bench_height: Some(3.0),
            fill_bench_width: Some(2.0),
            interval: Some(10.0),
            ..Default::default()
        };
        let d = Design::new(&r, |_| vec![]).unwrap();
        let w = Works::new(&d, &t);
        // kenar kotu 49,9. İki uçta dolgu (4,9 m → bir palye), ortada kazı (10,1 m → üç palye); iki yan, iki kenar
        let mut got: Vec<_> =
            w.benches.iter().map(|l| (l[0][0].round(), l[l.len() - 1][0].round(), (l[0][2] * 10.0).round() / 10.0)).collect();
        got.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let want = [(-50.0, -40.0, 46.9), (30.0, 170.0, 52.9), (60.0, 140.0, 55.9), (90.0, 110.0, 58.9), (240.0, 250.0, 46.9)];
        assert_eq!(got, want.iter().flat_map(|w| [*w; 4]).collect::<Vec<_>>());
        // seyrek kesit: x = −50'de dolgu, hemen ardındaki 40'ta kazı palyesi; aralarına çizgi çekilmez
        let sparse = Works::new(&Design::new(&Road { interval: Some(90.0), ..r.clone() }, |_| vec![]).unwrap(), &t);
        let ends: Vec<_> = sparse.benches.iter().map(|l| (l[0][0].round(), l[l.len() - 1][0].round())).collect();
        assert_eq!(ends, [(40.0, 130.0); 4]);
        for l in &w.benches {
            assert!(
                l.windows(2).all(|p| p[1][0] > p[0][0] && (p[1][1] - p[0][1]).abs() < 1e-9 && (p[1][2] - p[0][2]).abs() < 1e-9),
                "{l:?}"
            );
        }
    }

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
