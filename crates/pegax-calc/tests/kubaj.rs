//! Kübajın bağımsız denetimi: elle hesap, kapalı formül ve en kesit kullanmayan plan ızgarası.

use pegax_calc::alignment::Pi;
use pegax_calc::earthwork::{balance, cross_section, stations, table, End};
use pegax_calc::profile::Pvi;
use pegax_calc::road::{Design, Road};
use pegax_calc::station::Equation;
use pegax_tin::{analysis, Builder, Tin};

/// `f(x, y)` kotlu, `step` aralıklı üçgen ızgara.
fn terrain(size: [f64; 2], step: f64, f: impl Fn(f64, f64) -> f64) -> Tin {
    let mut b = Builder::default();
    let p = |i: usize, j: usize| {
        let (x, y) = (i as f64 * step - 100.0, j as f64 * step - size[1] / 2.0);
        [x, y, f(x, y)]
    };
    for i in 0..(size[0] / step) as usize {
        for j in 0..(size[1] / step) as usize {
            b.add([p(i, j), p(i + 1, j), p(i + 1, j + 1)], 0).unwrap();
            b.add([p(i, j), p(i + 1, j + 1), p(i, j + 1)], 0).unwrap();
        }
    }
    Tin::new(b.build().unwrap())
}

fn road(pis: &[[f64; 2]], z: &[(f64, f64)]) -> Road {
    Road {
        pis: pis.iter().map(|p| Pi { x: p[0], y: p[1], ..Default::default() }).collect(),
        pvis: z.iter().map(|p| Pvi { s: p.0, z: p.1, l: None, ..Default::default() }).collect(),
        lanes: Some(4.0),
        shoulder: Some(1.0),
        crossfall: Some(0.0),
        ditch_depth: Some(0.0),
        widening: false,
        superelevation: false,
        ..Default::default()
    }
}
fn design(r: &Road, t: &Tin) -> Design {
    Design::new(r, |a| analysis::ground_line(t, a.pis[0], a.pis[1])).unwrap()
}

/// Sıyrılmış zemin çizgisi ile tasarım arasında kalan yer, kübajın kazı + dolgu alanıdır.
#[test]
fn stripped_line_bounds_the_stripped_areas() {
    let t = terrain([400.0, 200.0], 10.0, |x, y| 50.0 + 0.3 * y + (x * 0.7 + y).sin() * 0.8);
    for z in [46.0, 50.0, 53.0] {
        let r = Road { topsoil: Some(0.4), pavement: Some(0.3), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, z), (200.0, z)]) };
        let d = design(&r, &t);
        for s in [20.0, 57.0, 131.0] {
            let c = cross_section(&d, &t, s);
            let parts: Vec<_> = c.stripped.split(|p| p[1].is_nan()).filter(|p| p.len() > 1).collect();
            // çizgi soldan sağa, tasarımın içinde; hiçbir yerde zeminin 0,4 m altından ayrılmaz
            assert!(c.stripped.windows(2).all(|w| w[1][0] >= w[0][0]));
            let areas = parts.iter().map(|p| {
                let inside: Vec<[f64; 2]> = c.design.iter().filter(|q| q[0] > p[0][0] && q[0] < p[p.len() - 1][0]).copied().collect();
                let end = |x: f64| {
                    let i = c.design.partition_point(|q| q[0] <= x).clamp(1, c.design.len() - 1);
                    let (a, b) = (c.design[i - 1], c.design[i]);
                    [x, a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])]
                };
                let line: Vec<[f64; 2]> = [vec![end(p[0][0])], inside, vec![end(p[p.len() - 1][0])]].concat();
                pegax_calc::earthwork::area(p, &line).0
            });
            let (cut, fill) = areas.fold((0.0, 0.0), |s, a| (s.0 + a.cut, s.1 + a.fill));
            assert!((cut - c.area.cut).abs() < 1e-6 && (fill - c.area.fill).abs() < 1e-6, "{z} {s}: {cut} {fill} {:?}", c.area);
        }
    }
    // düz zeminde yarma: şevin üst 0,4 m'si yerinde kalır, çizgi orada biter
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    let r = Road { topsoil: Some(0.4), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 46.0), (200.0, 46.0)]) };
    let c = cross_section(&design(&r, &t), &t, 50.0);
    let known: Vec<_> = c.stripped.iter().filter(|p| !p[1].is_nan()).collect();
    assert!((known[0][0] + 8.6).abs() < 1e-9 && (known[known.len() - 1][0] - 8.6).abs() < 1e-9, "{:?}", c.stripped);
    assert!(known.iter().all(|p| (p[1] - 49.6).abs() < 1e-9));
}

/// Düz zeminde yarma: taban 10 m, derinlik 4 m, şev 1:1 → (10 + 4)·4 = 56 m². Dolgu 1:1,5, 2 m → (10 + 3)·2 = 26 m².
#[test]
fn trapezoids_on_level_ground() {
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    let r = road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 46.0), (200.0, 46.0)]);
    let k = table(&design(&r, &t), &t);
    assert!((k.cut - 56.0 * 200.0).abs() < 1e-6 && k.fill == 0.0, "{k:?}");
    assert_eq!((k.rows.len(), k.open, k.missing), (11, 0, 0));
    assert!((k.rows[3].toes[0] + 9.0).abs() < 1e-9 && (k.rows[3].toes[1] - 9.0).abs() < 1e-9);

    let r = Road { compaction: Some(1.2), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 52.0), (200.0, 52.0)]) };
    let k = table(&design(&r, &t), &t);
    assert!((k.fill - 26.0 * 200.0).abs() < 1e-6 && k.cut == 0.0);
    assert!((k.rows.last().unwrap().mass + 1.2 * 26.0 * 200.0).abs() < 1e-6);

    // hendek (0,5 m derin, 0,5 m taban, 1:1,5) ve 0,6 m üstyapı: yan başına hendek alanı + platformda kazı
    let r = Road { ditch_depth: Some(0.5), pavement: Some(0.6), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 46.0), (200.0, 46.0)]) };
    let c = cross_section(&design(&r, &t), &t, 50.0);
    let side = 0.75 * (4.0 + 4.5) / 2.0 + 0.5 * 4.5 + 4.5 * 4.5 / 2.0;
    assert!((c.area.cut - (10.0 * 4.6 + 2.0 * side)).abs() < 1e-9, "{:?}", c.area);
    assert_eq!(c.ends, [End::Cut, End::Cut]);
}

/// Yan eğimli zemin (%20): şev uçları kapalı formülle. Sağda zemin yükselir.
#[test]
fn toes_on_a_side_slope() {
    let t = terrain([400.0, 200.0], 10.0, |_, y| 50.0 - 0.2 * y);
    let r = road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 50.0), (200.0, 50.0)]);
    let c = cross_section(&design(&r, &t), &t, 100.0);
    assert_eq!(c.ends, [End::Fill, End::Cut]);
    // sağ: 50 + 0,2x = 50 + (x − 5) → x = 6,25; sol: −0,2x = −(x − 5)/1,5 → x = 7,142857
    assert!((c.design.last().unwrap()[0] - 6.25).abs() < 1e-9 && (c.design[0][0] + 50.0 / 7.0).abs() < 1e-9, "{:?}", c.design);
    // üçgen alanlar: tabanı 5 m, uç kotu farkı 1 m olan üçgen + şev üçgeni
    assert!((c.area.cut - 1.25 * 5.0 / 2.0).abs() < 1e-9 && (c.area.fill - (50.0 / 7.0 * 0.2) * 5.0 / 2.0).abs() < 1e-9, "{:?}", c.area);
}

/// Yüzeyin dışına taşan yol sessizce eksik hesaplanmaz.
#[test]
fn sections_off_the_surface_are_counted() {
    let t = terrain([200.0, 40.0], 10.0, |_, _| 50.0);
    let r = road(&[[0.0, 0.0], [150.0, 0.0]], &[(0.0, 30.0), (150.0, 30.0)]);
    let k = table(&design(&r, &t), &t);
    assert_eq!(k.open, k.rows.len());
    assert!(k.missing > 0 && k.missing < k.rows.len());
    assert!(k.rows[0].toes.iter().all(|t| t.is_nan()));
}

/// En kesit yöntemi, tasarımı her ızgara noktasında eksene en yakın yerden hesaplayan plan ızgarasıyla aynı hacmi verir
/// (dalgalı zemin, kurp, düşey kurp). Kurp düzeltmesi olmadan fark belirgin, onunla yok denecek kadar azdır.
#[test]
fn volume_agrees_with_a_plan_grid() {
    let f = |x: f64, y: f64| 100.0 + 0.05 * y + 4.0 * (x / 60.0).sin() + 1.5 * (y / 25.0).cos();
    let t = terrain([700.0, 700.0], 5.0, f);
    let mut r = road(&[[0.0, -100.0], [250.0, -100.0], [330.0, 150.0]], &[(0.0, 97.0), (180.0, 104.0), (440.0, 99.0)]);
    (r.pis[1].r, r.pis[1].ls, r.interval) = (Some(90.0), Some(30.0), Some(1.0));
    let d = design(&r, &t);
    let plain = table(&d, &t);
    r.curve_correction = true;
    let d = design(&r, &t);
    let corrected = table(&d, &t);
    assert_eq!((corrected.open, corrected.missing), (0, 0));

    // eksen noktaları sık; her ızgara noktası için en yakın eksen parçası
    let length = d.alignment.length;
    let axis: Vec<[f64; 2]> = (0..=(length * 2.0) as usize).map(|i| d.alignment.at(i as f64 * 0.5).p).collect();
    let (mut cut, mut fill) = (0.0, 0.0);
    let h = 0.5;
    let half = 5.0;
    for i in 0..1000 {
        for j in 0..800 {
            let (x, y) = (-60.0 + (i as f64 + 0.5) * h, -170.0 + (j as f64 + 0.5) * h);
            let near = |p: &[f64; 2]| (p[0] - x).powi(2) + (p[1] - y).powi(2);
            // kaba arama, sonra doğru üstünde inceltme
            let Some((k, _)) = axis.iter().enumerate().step_by(8).map(|(k, p)| (k, near(p))).min_by(|a, b| a.1.total_cmp(&b.1)) else {
                continue;
            };
            if near(&axis[k]) > 60.0 * 60.0 {
                continue;
            }
            let k = (k.saturating_sub(8)..(k + 9).min(axis.len())).min_by(|a, b| near(&axis[*a]).total_cmp(&near(&axis[*b]))).unwrap();
            let at = d.alignment.at(k as f64 * 0.5);
            let along = (x - at.p[0]) * at.u[0] + (y - at.p[1]) * at.u[1];
            let s = k as f64 * 0.5 + along;
            if !(0.0..=length).contains(&s) {
                continue;
            }
            let at = d.alignment.at(s);
            let off = ((x - at.p[0]) * at.u[1] - (y - at.p[1]) * at.u[0]).abs();
            let (z, g) = (d.profile.z(s), t.z_at(x, y));
            let dh = if off <= half {
                g - z
            } else {
                // şev bölgesi: zemin kazı şevinin üstünde ya da dolgu şevinin altında
                let (up, down) = (z + (off - half), z - (off - half) / 1.5);
                if g > up {
                    g - up
                } else if g < down {
                    g - down
                } else {
                    0.0
                }
            };
            if dh > 0.0 {
                cut += dh * h * h;
            } else {
                fill -= dh * h * h;
            }
        }
    }
    let rel = |a: f64, b: f64| ((a - b) / b).abs();
    eprintln!("ızgara {cut:.1} {fill:.1}; düzeltmeli {:.1} {:.1}; düz {:.1} {:.1}", corrected.cut, corrected.fill, plain.cut, plain.fill);
    assert!(cut > 1000.0 && fill > 1000.0);
    assert!(rel(corrected.cut, cut) < 0.001 && rel(corrected.fill, fill) < 0.001);
    assert!(rel(plain.cut, cut) + rel(plain.fill, fill) > rel(corrected.cut, cut) + rel(corrected.fill, fill));
}

/// Örneklemesiz zemin kesiti, noktadan okunan kotla her yerde aynıdır; delik ve kenar üstünden geçiş dahil.
#[test]
fn ground_line_is_exact() {
    let f = |x: f64, y: f64| 100.0 + 5.0 * (x / 17.0).sin() * (y / 13.0).cos();
    let whole = terrain([300.0, 200.0], 7.0, f);
    let mut b = Builder::default();
    for k in 0..whole.m.triangle_count() {
        let c = whole.m.corners(k).map(|v| whole.m.world(v));
        let hole = c.iter().all(|p| (p[0] - 20.0).hypot(p[1]) < 30.0);
        if !hole {
            b.add(c, 0).unwrap();
        }
    }
    let t = Tin::new(b.build().unwrap());
    let edge = -100.0 + 7.0 * 10.0;
    for (a, b) in
        [([-120.0, -80.0], [210.0, 70.0]), ([edge, -120.0], [edge, 120.0]), ([90.0, 40.0], [-60.0, -44.0]), ([-90.0, 5.0], [150.0, 5.0])]
    {
        let line = analysis::ground_line(&t, a, b);
        let l = f64::hypot(b[0] - a[0], b[1] - a[1]);
        assert!(line.windows(2).all(|w| w[1][0] >= w[0][0]));
        for i in 1..2000 {
            // üçgen kenarına tam denk gelmesin
            let d = l * (i as f64 + 0.371) / 2001.0;
            let z = t.z_at(a[0] + (b[0] - a[0]) * d / l, a[1] + (b[1] - a[1]) * d / l);
            let k = line.partition_point(|p| p[0] <= d);
            let got = if k == 0 || k == line.len() {
                f64::NAN
            } else {
                let (p, q) = (line[k - 1], line[k]);
                p[1] + (q[1] - p[1]) * (d - p[0]) / (q[0] - p[0])
            };
            assert!((z - got).abs() < 1e-6 || z.is_nan() && got.is_nan(), "{a:?} {d}: {z} {got}");
        }
    }
}

#[test]
fn sections_fall_on_round_stations() {
    let t = terrain([400.0, 40.0], 20.0, |_, _| 5.0);
    let mut r = road(&[[0.0, 0.0], [200.0, 0.0]], &[(12_345.5, 1.0), (12_545.5, 1.0)]);
    r.start = 12_345.5;
    let v = stations(&design(&r, &t));
    assert_eq!((&v[..3], v[v.len() - 1], v.len()), (&[0.0, 14.5, 34.5][..], 200.0, 12));
    // 12+400 = 12+510: 54,5 m'de atlar; sonraki kesitler yeni istasyonun katlarında, eşitliğin kendisinde de kesit var
    r.equations = vec![Equation { at: 12_400.0, ahead: 12_510.0, decreasing: false }];
    let v = stations(&design(&r, &t));
    assert_eq!((&v[..6], v[v.len() - 1]), (&[0.0, 14.5, 34.5, 54.5, 64.5, 84.5][..], 200.0));
}

#[test]
fn stations_include_the_main_points() {
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    let mut r = road(&[[0.0, 0.0], [150.0, 0.0], [220.0, 60.0]], &[(0.0, 50.0), (100.0, 53.0), (240.0, 50.0)]);
    (r.pis[1].r, r.pis[1].ls) = (Some(60.0), Some(20.0));
    r.pvis[1].l = Some(40.0);
    let d = design(&r, &t);
    let v = stations(&d);
    let c = d.alignment.curves[0];
    for s in [0.0, 20.0, 80.0, 120.0, c.ts, c.sc, c.cs, c.st, d.alignment.length] {
        assert!(v.iter().any(|q| (q - s).abs() < 0.011), "{s}: {v:?}");
    }
    assert!(v.windows(2).all(|w| w[1] > w[0]));
}

/// Zemin–tasarım kesişimi köşelere denk gelmeyince de alanlar doğrudur: kesişim x = 1'de, uçlar 6 ve −7,5714'te.
#[test]
fn crossing_between_vertices() {
    let t = terrain([400.0, 200.0], 10.0, |_, y| 50.0 - 0.2 * y);
    let r = road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 50.2), (200.0, 50.2)]);
    let c = cross_section(&design(&r, &t), &t, 100.0);
    assert!((c.area.cut - 0.8 * 5.0 / 2.0).abs() < 1e-9 && (c.area.fill - 1.2 * (53.0 / 7.0 + 1.0) / 2.0).abs() < 1e-9, "{:?}", c.area);
}

/// Şev 0: dik duvar.
#[test]
fn zero_slope_is_a_wall() {
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    for (z, want) in [(46.0, [40.0, 0.0]), (52.0, [0.0, 20.0])] {
        let r = Road { cut_slope: Some(0.0), fill_slope: Some(0.0), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, z), (200.0, z)]) };
        let c = cross_section(&design(&r, &t), &t, 100.0);
        assert!((c.area.cut - want[0]).abs() < 0.1 && (c.area.fill - want[1]).abs() < 0.1, "{:?}", c.area);
        assert!(!c.ends.contains(&End::Open));
    }
}

/// Merkezi kurbun merkezinde olan koni zeminde kesit kurp boyunca aynıdır; hacim Pappus–Guldin ile kapalı formüldür:
/// kazı üçgeni (0; 5; 6,25), dolgu üçgeni (0; 5; 7,1429), ağırlık merkezleri tabanların ortalaması.
#[test]
fn curve_correction_by_hand() {
    // sol kurp: merkez (100, 60), R = 60
    let t = terrain([320.0, 300.0], 1.0, |x, y| 50.0 + 0.2 * ((x - 100.0).hypot(y - 60.0) - 60.0));
    let mut r = road(&[[0.0, 0.0], [160.0, 0.0], [160.0, 140.0]], &[(0.0, 50.0), (250.0, 50.0)]);
    (r.pis[1].r, r.pis[1].ls, r.interval, r.curve_correction) = (Some(60.0), Some(0.0), Some(2.0), true);
    let d = design(&r, &t);
    let c = d.alignment.curves[0];
    let k = table(&d, &t);
    let (mut cut, mut fill, mut length) = (0.0, 0.0, 0.0);
    for w in k.rows.windows(2).filter(|w| w[0].s >= c.sc - 1e-6 && w[1].s <= c.cs + 1e-6) {
        cut += w[1].cut_volume;
        fill += w[1].fill_volume;
        length += w[1].s - w[0].s;
    }
    assert!((length - 60.0 * std::f64::consts::FRAC_PI_2).abs() < 0.02, "{length}");
    let toe = 50.0 / 7.0;
    let want = [3.125 * length * (1.0 + 11.25 / 3.0 / 60.0), 0.5 * toe * length * (1.0 - (5.0 + toe) / 3.0 / 60.0)];
    assert!((cut / want[0] - 1.0).abs() < 0.005 && (fill / want[1] - 1.0).abs() < 0.005, "{cut} {fill} {want:?}");
}

/// Düz zeminde 12 m yarma, 5 m'de bir 3 m palye, şev 1:1: kesit elle kurulur. Dolguda 7 m, 1:1,5, 3 m'de bir 2 m palye.
#[test]
fn benches_by_hand() {
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    let line = [[0.0, 0.0], [200.0, 0.0]];
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} ≠ {b}");
    let r = Road { cut_bench_height: Some(5.0), cut_bench_width: Some(3.0), ..road(&line, &[(0.0, 38.0), (200.0, 38.0)]) };
    let c = cross_section(&design(&r, &t), &t, 50.0);
    let right: Vec<_> = c.design.iter().filter(|p| p[0] >= 5.0).copied().collect();
    let want = [[5.0, 38.0], [10.0, 43.0], [13.0, 43.0], [18.0, 48.0], [21.0, 48.0], [23.0, 50.0]];
    assert_eq!(right.len(), want.len(), "{right:?}");
    right.iter().zip(want).for_each(|(p, q)| (near(p[0], q[0]), near(p[1], q[1])).1);
    // platform 10×12; bir yanda 5×(12+7)/2 + 3×7 + 5×(7+2)/2 + 3×2 + 2×2/2
    near(c.area.cut, 120.0 + 2.0 * (47.5 + 21.0 + 22.5 + 6.0 + 2.0));

    // eğimli palye: aşağıya %10 (dolguda dışarı alçalır)
    let r = Road {
        fill_bench_height: Some(3.0),
        fill_bench_width: Some(2.0),
        bench_slope: Some(10.0),
        ..road(&line, &[(0.0, 57.0), (200.0, 57.0)])
    };
    let c = cross_section(&design(&r, &t), &t, 50.0);
    let right: Vec<_> = c.design.iter().filter(|p| p[0] >= 5.0).copied().collect();
    let want = [[5.0, 57.0], [9.5, 54.0], [11.5, 53.8], [16.0, 50.8], [18.0, 50.6], [18.9, 50.0]];
    assert_eq!(right.len(), want.len(), "{right:?}");
    right.iter().zip(want).for_each(|(p, q)| (near(p[0], q[0]), near(p[1], q[1])).1);
    // zemin palyenin üstünde biter: 5 m yarmada, içe eğimli palye zemine değmeden şev sürer
    let r = Road {
        cut_bench_height: Some(4.0),
        cut_bench_width: Some(3.0),
        bench_slope: Some(-10.0),
        ..road(&line, &[(0.0, 45.0), (200.0, 45.0)])
    };
    let c = cross_section(&design(&r, &t), &t, 50.0);
    near(c.design.last().unwrap()[0], 5.0 + 4.0 + 3.0 + 1.3);
}

/// Sıyırma elle: 0,3 m bitkisel toprak, düz zemin.
#[test]
fn topsoil_by_hand() {
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} ≠ {b}");
    let at = |z: f64| {
        let r = Road { topsoil: Some(0.3), compaction: Some(1.2), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, z), (200.0, z)]) };
        let d = design(&r, &t);
        (cross_section(&d, &t, 50.0).area, table(&d, &t))
    };
    // 4 m yarma: üstten 0,3 m'lik yamuk (üst genişlik 18, alt 17,4) sıyırma, kalan 56 − 5,31 kazı
    let (a, k) = at(46.0);
    near(a.strip, 0.3 * (18.0 + 17.4) / 2.0);
    near(a.cut, 56.0 - 5.31);
    near(a.fill, 0.0);
    assert!((k.strip - 5.31 * 200.0).abs() < 1e-6 && (k.rows.last().unwrap().mass - k.cut).abs() < 1e-6);
    // 2 m dolgu: tabanı 16 m, sıyrılan 16×0,3 dolguyla tamamlanır
    let (a, k) = at(52.0);
    near(a.strip, 4.8);
    near(a.fill, 26.0 + 4.8);
    near(a.cut, 0.0);
    assert!((k.rows.last().unwrap().mass + 1.2 * k.fill).abs() < 1e-6);
    // 0,1 m yarma: platformun altındaki toprak bütün alınır, 0,2 m geri doldurulur; şevde yalnız kazılan (üçgen 0,1×0,1/2)
    let (a, _) = at(49.9);
    near(a.strip, 10.0 * 0.3 + 0.01);
    near(a.fill, 10.0 * 0.2);
    near(a.cut, 0.0);
}

/// Dalgalı zemin, kurp, hendek, üstyapı, palye: sıyırmalı kesitler eksene dik yönde tek tek noktalardan toplanan alanlarla aynıdır ve
/// dolgu − kazı − sıyırma, sıyırmasız dolgu − kazıya eşittir (alanda da kurp düzeltmesinin momentinde de).
#[test]
fn topsoil_agrees_with_point_sums() {
    let f = |x: f64, y: f64| 112.0 + 0.12 * y + 7.0 * (x / 60.0).sin() + 1.5 * (y / 9.0).cos();
    let t = terrain([700.0, 700.0], 5.0, f);
    let mut r = Road {
        pavement: Some(0.4),
        ditch_depth: Some(0.5),
        cut_bench_height: Some(3.0),
        cut_bench_width: Some(2.0),
        fill_bench_height: Some(2.5),
        fill_bench_width: Some(1.5),
        bench_slope: Some(4.0),
        ..road(&[[0.0, -100.0], [250.0, -100.0], [330.0, 150.0]], &[(0.0, 97.0), (180.0, 104.0), (440.0, 99.0)])
    };
    (r.pis[1].r, r.pis[1].ls, r.curve_correction) = (Some(90.0), Some(30.0), true);
    let plain = design(&r, &t);
    let depth = 0.35;
    r.topsoil = Some(depth);
    let d = design(&r, &t);
    let (mut seen, mut shallow) = ([0; 2], 0);
    for i in 0..=80 {
        let s = d.alignment.length * i as f64 / 80.0;
        let (a, b) = (cross_section(&plain, &t, s), cross_section(&d, &t, s));
        assert_eq!((&a.design, a.ends), (&b.design, b.ends));
        assert!((b.area.fill - b.area.cut - b.area.strip - (a.area.fill - a.area.cut)).abs() < 1e-8, "{s}");
        let moment = |a: &pegax_calc::earthwork::Area| a.fill_moment - a.cut_moment - a.strip_moment;
        assert!((moment(&b.area) - moment(&a.area)).abs() < 1e-7, "{s}");
        b.ends.iter().for_each(|e| seen[(*e == End::Fill) as usize] += 1);

        // noktalardan: her noktada kazılan dip, tasarım ve zeminden
        let at = d.alignment.at(s);
        let edge = [-1.0, 1.0].map(|k| k * d.half_width(&d.sides(s)[(k > 0.0) as usize]));
        let (x0, x1) = (b.design[0][0], b.design[b.design.len() - 1][0]);
        let n = 20_000;
        let w = (x1 - x0) / n as f64;
        let mut sum = [0.0; 3];
        for j in 0..n {
            let x = x0 + (j as f64 + 0.5) * w;
            let k = b.design.partition_point(|p| p[0] <= x);
            let (p, q) = (b.design[k - 1], b.design[k]);
            let z = p[1] + (q[1] - p[1]) * (x - p[0]) / (q[0] - p[0]);
            let p = at.aside(x);
            let g = t.z_at(p[0], p[1]);
            let in_cut = (x < edge[0] && b.ends[0] == End::Cut) || (x > edge[1] && b.ends[1] == End::Cut);
            let bottom = if in_cut { z } else { z.min(g - depth) };
            shallow += (!in_cut && z < g && z > g - depth) as usize;
            let strip = depth.min(g - bottom);
            sum[0] += (g - strip - bottom) * w;
            sum[1] += (z - bottom) * w;
            sum[2] += strip * w;
        }
        for (got, want) in [b.area.cut, b.area.fill, b.area.strip].into_iter().zip(sum) {
            assert!((got - want).abs() < 2e-3 * (1.0 + want), "{s}: {got} {want}");
        }
    }
    // tabloda da: toplam ve her satır, kurp düzeltmesiyle
    let (a, b) = (table(&plain, &t), table(&d, &t));
    assert!((b.fill - b.cut - b.strip - (a.fill - a.cut)).abs() < 1e-5 && b.strip > 1000.0);
    for (p, q) in a.rows.iter().zip(&b.rows) {
        assert!((q.fill_volume - q.cut_volume - q.strip_volume - (p.fill_volume - p.cut_volume)).abs() < 1e-6, "{}", p.s);
    }
    // örnek her durumu içeriyor
    assert!(seen[0] > 20 && seen[1] > 20 && shallow > 100, "{seen:?} {shallow}");
}

/// Yüzeyin bittiği ve delik olduğu yerde de sıyırma, zemini bilinen bütün genişliktedir.
#[test]
fn topsoil_up_to_the_end_of_the_surface() {
    let f = |x: f64, y: f64| 50.0 + 0.03 * y + 0.5 * (x / 20.0).sin();
    let whole = terrain([400.0, 40.0], 5.0, f);
    let mut b = Builder::default();
    for k in 0..whole.m.triangle_count() {
        let c = whole.m.corners(k).map(|v| whole.m.world(v));
        // sağ platformun altında delik
        if !c.iter().all(|p| (40.0..=60.0).contains(&p[0]) && (-5.0..=0.0).contains(&p[1])) {
            b.add(c, 0).unwrap();
        }
    }
    let t = Tin::new(b.build().unwrap());
    let line = [[0.0, 0.0], [200.0, 0.0]];
    for z in [20.0, 49.9, 90.0] {
        let mut r = road(&line, &[(0.0, z), (200.0, z)]);
        let a = design(&r, &t);
        r.topsoil = Some(0.3);
        let b = design(&r, &t);
        for s in [10.0, 47.0, 50.0, 90.0] {
            let (p, q) = (cross_section(&a, &t, s), cross_section(&b, &t, s));
            assert_eq!(p.missing, s == 47.0 || s == 50.0);
            let (p, q) = (p.area, q.area);
            assert!((q.fill - q.cut - q.strip - (p.fill - p.cut)).abs() < 1e-9, "{z} {s}: {p:?} {q:?}");
            assert!((q.fill_moment - q.cut_moment - q.strip_moment - (p.fill_moment - p.cut_moment)).abs() < 1e-8, "{z} {s}");
        }
    }
}

/// Palye kenarları elle: solda dolgu, sağda kazı; zemin son palyenin ortasında buluşursa dış kenar yoktur.
#[test]
fn bench_edges_by_hand() {
    // eksene dik eğim: sağda +, solda −; yol +x yönünde, sağ −y
    let t = terrain([400.0, 200.0], 10.0, |_, y| 50.0 - 0.5 * y);
    let r = Road {
        cut_bench_height: Some(2.0),
        cut_bench_width: Some(3.0),
        fill_bench_height: Some(2.0),
        fill_bench_width: Some(4.0),
        bench_slope: Some(10.0),
        ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 50.0), (200.0, 50.0)])
    };
    let d = design(&r, &t);
    let c = cross_section(&d, &t, 50.0);
    let near = |p: [f64; 2], q: [f64; 2]| assert!((p[0] - q[0]).abs() < 1e-9 && (p[1] - q[1]).abs() < 1e-9, "{p:?} ≠ {q:?}");
    let [left, right] = &c.benches;
    // kazı, 1:1: zemin 50 + x/2. (7; 52) → (10; 52,3); (12; 54,3) → (15; 54,6) … palyeli şev ortalama 0,46 eğimle zemine geç yetişir
    assert!(right.len() >= 2 && right.iter().all(|b| b.cut));
    near(right[0].near, [7.0, 52.0]);
    near(right[0].far.unwrap(), [10.0, 52.3]);
    near(right[1].near, [12.0, 54.3]);
    // dolgu, 1:1,5: (−8; 48) → (−12; 47,6); (−15; 45,6) → …
    assert!(left.len() >= 2 && left.iter().all(|b| !b.cut));
    near(left[0].near, [-8.0, 48.0]);
    near(left[0].far.unwrap(), [-12.0, 47.6]);
    near(left[1].near, [-15.0, 45.6]);
    // hepsi tasarım çizgisinin köşesidir
    for p in c.benches.iter().flatten().flat_map(|b| [Some(b.near), b.far]).flatten() {
        assert!(c.design.contains(&p), "{p:?}");
    }

    // düz zemin, 4 m'de palye, 4,2 m yarma, %10 eğim: palye 2 m'de zemine çıkar
    let t = terrain([400.0, 200.0], 10.0, |_, _| 50.0);
    let r = Road {
        cut_bench_height: Some(4.0),
        cut_bench_width: Some(3.0),
        bench_slope: Some(10.0),
        ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 45.8), (200.0, 45.8)])
    };
    let d = design(&r, &t);
    let c = cross_section(&d, &t, 50.0);
    for (b, k) in c.benches.iter().zip([-1.0, 1.0]) {
        assert_eq!((b.len(), b[0].far), (1, None));
        near(b[0].near, [k * 9.0, 49.8]);
    }
    let k = table(&d, &t);
    assert_eq!(k.benches.len(), 2 * k.rows.len());
    assert!(k.benches.iter().enumerate().all(|(i, b)| (b.0, b.1, b.2) == (i / 2, i % 2, 0)));
}

/// Eksene dik %10 eğimli düzlemde denge kotu kapalı formülden: eksende `h` yüksek platformun kazısı ve dolgusu iki üçgendir.
#[test]
fn balance_meets_the_closed_form() {
    let g = 0.1;
    let t = terrain([400.0, 200.0], 10.0, |_, y| 50.0 - g * y);
    let areas = |h: f64| {
        let (up, down, x0) = (5.0 * g - h, 5.0 * g + h, h / g);
        // kazı şevi 1:1, dolgu 1:1,5
        (up / 2.0 * (5.0 - x0 + up / (1.0 - g)), down / 2.0 * (5.0 + x0 + down / (1.0 / 1.5 - g)))
    };
    for k in [1.0, 1.2] {
        let (mut lo, mut hi) = (-0.5, 0.5);
        for _ in 0..60 {
            let m = (lo + hi) / 2.0;
            let (cut, fill) = areas(m);
            if cut > k * fill {
                lo = m;
            } else {
                hi = m;
            }
        }
        for z in [43.0, 50.0, 71.5] {
            let r = Road { compaction: Some(k), ..road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, z), (200.0, z)]) };
            let (by, pvis) = balance(&r, &t, None, |_| vec![]).unwrap();
            assert!((z + by - (50.0 + lo)).abs() < 0.0151 && pvis.iter().all(|p| (p.z - (50.0 + lo)).abs() < 0.0101), "{k} {z}: {by} {lo}");
        }
    }
}

/// Yalnız seçilen some noktası oynar; bulunan kotun 1 cm altı ve üstü dengeye daha yakın değildir.
#[test]
fn balance_moves_only_the_chosen_point() {
    let t = terrain([500.0, 200.0], 10.0, |x, y| 50.0 + 3.0 * (x / 60.0).sin() + 0.05 * y);
    let mut r = road(&[[0.0, 0.0], [300.0, 0.0]], &[(300.0, 51.0), (0.0, 50.0), (140.0, 58.0)]);
    r.start = 1000.0;
    r.pvis.iter_mut().for_each(|p| p.s += 1000.0);
    r.pvis[2].l = Some(60.0);
    let (_, pvis) = balance(&r, &t, Some(1), |_| vec![]).unwrap();
    assert!((pvis[0].s, pvis[0].z, pvis[2].s, pvis[2].z) == (1000.0, 50.0, 1300.0, 51.0) && pvis[1].l == Some(60.0));
    let spare = |by: f64| {
        let mut r = r.clone();
        r.pvis = pvis.clone();
        r.pvis[1].z += by;
        table(&design(&r, &t), &t).rows.last().unwrap().mass
    };
    assert!(spare(-0.01) > 0.0 && spare(0.01) < 0.0 && spare(0.0).abs() < spare(0.01).abs().max(spare(-0.01).abs()));
    assert!(balance(&r, &t, Some(3), |_| vec![]).is_none());
}

/// Dever diyagramının köşeleri arasındaki doğrular, her yerde tasarımın eğimidir.
#[test]
fn crossfall_diagram_is_the_design() {
    let mut r = road(&[[0.0, 0.0], [300.0, 0.0], [500.0, 250.0], [900.0, 250.0]], &[(0.0, 50.0), (900.0, 50.0)]);
    (r.superelevation, r.crossfall) = (true, None);
    let d = Design::new(&r, |_| vec![]).unwrap();
    let c = d.crossfalls();
    assert!(c[0][0] == 0.0 && c[c.len() - 1][0] == d.alignment.length && c.len() > 6);
    assert!(c.iter().any(|c| c[1] > 0.02) && c.iter().any(|c| c[2] > 0.02));
    for i in 1..c.len() {
        for f in [0.25, 0.5, 0.9] {
            let at = |k: usize| c[i - 1][k] + (c[i][k] - c[i - 1][k]) * f;
            let got = d.sides(at(0));
            assert!((got[0].slope - at(1)).abs() < 1e-9 && (got[1].slope - at(2)).abs() < 1e-9, "{}", at(0));
        }
    }
}

/// Kütle eğrisi depoda düşer, ariyette yükselir; kazı ve dolgu hacmi değişmez.
#[test]
fn mass_curve_steps_at_depots_and_borrow_pits() {
    let t = terrain([400.0, 200.0], 10.0, |x, _| 50.0 + (x / 30.0).sin());
    let plain = road(&[[0.0, 0.0], [200.0, 0.0]], &[(0.0, 50.0), (200.0, 50.0)]);
    let pit = |s: f64, volume: f64| pegax_calc::road::Depot { name: String::new(), s, volume };
    let with = Road { depots: vec![pit(0.0, 40.0), pit(65.0, -300.0), pit(140.0, 120.0)], ..plain.clone() };
    let (a, b) = (table(&design(&plain, &t), &t), table(&design(&with, &t), &t));
    assert_eq!((a.cut, a.fill, a.rows.len()), (b.cut, b.fill, b.rows.len()));
    for (p, q) in a.rows.iter().zip(&b.rows) {
        let jump = 40.0 - if p.s >= 65.0 { 300.0 } else { 0.0 } + if p.s >= 140.0 { 120.0 } else { 0.0 };
        assert!((q.mass - p.mass - jump).abs() < 1e-9, "{}: {} {}", p.s, p.mass, q.mass);
    }
}
