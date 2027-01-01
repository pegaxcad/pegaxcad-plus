//! Yüzey denetimi ve biçim işleri: `tasarim/v3/referans/yuzey` değerleri ve kapalı formüller.

use pegax_tin::repair::{repair, suspects, Fix, Fixed, Mesh, Options, Place};
use pegax_tin::surface::{build, inspect, Surface};
use pegax_tin::{analysis, prism, shape, Tin};
use serde_json::Value;
use std::collections::HashMap;

fn json(name: &str) -> Value {
    let p = format!("{}/../../tasarim/v3/referans/yuzey/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}
fn close(a: f64, b: f64, by: f64, what: &str) {
    assert!((a - b).abs() <= by, "{what}: {a} beklenen {b}");
}
fn sample() -> (Surface, Fixed) {
    let d = json("girdi.json");
    let p: Vec<[f64; 3]> = d["noktalar"].as_array().unwrap().iter().map(|p| [0, 1, 2].map(|k| p[k].as_f64().unwrap())).collect();
    let b: Vec<[usize; 2]> =
        d["kirik_hatlar"].as_array().unwrap().iter().map(|e| [0, 1].map(|k| e[k].as_u64().unwrap() as usize)).collect();
    let fixed = Fixed::new(b.iter().map(|e| e.map(|i| [p[i][0], p[i][1]])));
    (build(&p, &b, None, 0.0, "Zemin").surface.unwrap(), fixed)
}
fn matches(s: &Surface, want: &Value, what: &str) {
    let q = inspect(s, 6.0, 3.0);
    let have = [s.tri.len(), s.x.len(), q.long_edge.len(), q.thin.len(), q.spikes.len(), q.steep.len(), q.flat.len()];
    let want_n = ["ucgen", "kose", "uzun", "ince", "sivri", "dik", "duz"].map(|k| want[k].as_u64().unwrap() as usize);
    assert_eq!(have, want_n, "{what}");
    close(s.plan_area(), want["alan"].as_f64().unwrap(), 0.05, what);
}
fn tin(s: &Surface) -> Tin {
    Tin::new(s.to_tin().unwrap())
}

#[test]
fn the_reference_surface_step_by_step() {
    let ((s, fixed), want) = (sample(), json("beklenen.json"));
    matches(&s, &want["ham"], "ham");
    let none = Options { long: 30.0, spikes: false, flat: false, ridge: false, thin: false, angle: 3.0 };
    for (o, name) in [
        (none, "adim1_dis_kenar_30m"),
        (Options { spikes: true, ..none }, "adim2_sivri"),
        (Options { spikes: true, flat: true, ..none }, "adim3_duz"),
        (Options { spikes: true, flat: true, thin: true, ..none }, "adim4_ince"),
    ] {
        matches(&repair(&s, &fixed, &o).0, &want[name], name);
    }
    let all = Options { spikes: true, flat: true, thin: true, ..none };
    let v = prism::volume(&tin(&s), prism::Design::Surface(&tin(&repair(&s, &fixed, &all).0)), None);
    close(v.cut, want["ham_ile_sonuc_farki_m3"]["kazi"].as_f64().unwrap(), 0.1, "kazı");
    close(v.fill, 0.0, 0.05, "dolgu");
    // 118 m eğrisinin içi tepedir: üretilen noktalar eğrinin üstünde, yarım aralığın altında
    let (r, fixes) = repair(&s, &fixed, &Options { ridge: true, ..all });
    let q = inspect(&r, 6.0, 3.0);
    assert!(q.flat.is_empty(), "{q:?}");
    close(r.plan_area(), want["adim4_ince"]["alan"].as_f64().unwrap(), 0.05, "alan");
    let z: Vec<f64> = fixes.iter().filter_map(|f| if let Fix::Add(p) = f { Some(p[2]) } else { None }).collect();
    assert!(z.len() == 4 && z.iter().all(|z| *z > 118.0 && *z <= 118.5), "{z:?}");
}

#[test]
fn a_ridge_gets_its_point() {
    // sırtın iki yanındaki aynı kotlu eşyükseltiler: aradaki üçgenler düzdür
    let mut p = vec![];
    for k in 0..12 {
        for (row, y) in [0.0, 8.0, 16.0, 22.0, 30.0, 38.0].into_iter().enumerate() {
            p.push([k as f64 * 7.0 + if row % 2 == 1 { 3.0 } else { 0.0 }, y, [100.0, 102.0, 104.0, 104.0, 102.0, 100.0][row]]);
        }
    }
    let s = build(&p, &[], None, 0.0, "z").surface.unwrap();
    let flat = |s: &Surface| inspect(s, 6.0, 3.0).flat.len();
    let (t, fixes) = repair(&s, &Fixed::default(), &Options { thin: false, angle: 50.0, ..Default::default() });
    assert!(flat(&s) > 10 && flat(&t) == 0, "{} → {}", flat(&s), flat(&t));
    close(t.plan_area(), s.plan_area(), 1e-9, "alan");
    let z: Vec<f64> = fixes.iter().filter_map(|f| if let Fix::Add(p) = f { Some(p[2]) } else { None }).collect();
    assert!(!z.is_empty() && z.iter().all(|z| *z > 104.0 && *z < 106.0), "sırt yukarı çıkar: {z:?}");
}

#[test]
fn the_doubtful_levels() {
    let ((s, fixed), want) = (sample(), json("beklenen.json"));
    let (s, _) = repair(&s, &fixed, &Options { long: 30.0, ridge: false, ..Default::default() });
    let list = suspects(&s, &fixed);
    let first = &list[0];
    assert_eq!(first.place, Place::Inside);
    for (have, want) in list.iter().zip(want["supheli_kot_siralamasi"].as_array().unwrap()) {
        let n = |k: &str| want[k].as_f64().unwrap();
        close(have.at[0], n("y"), 0.001, "Y");
        close(have.at[1], n("x"), 0.001, "X");
        close(have.expected, n("beklenen"), 0.02, "beklenen kot");
        close(have.times, n("kat"), 0.3, "kat");
    }
}

struct Random(u64);
impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn surface(&mut self, n: usize) -> (Surface, Fixed) {
        // kareli kot farkı düz üçgen, sıkışık noktalar ince üçgen doğurur
        let mut p: Vec<[f64; 3]> = (0..n)
            .map(|_| {
                let (x, y) = (200.0 * self.next(), 150.0 * self.next());
                [x, if self.next() < 0.2 { 0.02 * y } else { y }, (100.0 + 5.0 * (x / 40.0).sin() + 0.05 * y).round()]
            })
            .collect();
        for _ in 0..2 {
            let k = (self.next() * n as f64) as usize;
            p[k][2] += 30.0;
        }
        let e: Vec<[usize; 2]> = (0..4).map(|k| [k, k + 1]).collect();
        let fixed = Fixed::new(e.iter().map(|e| e.map(|i| [p[i][0], p[i][1]])));
        (build(&p, &e, None, 0.0, "z").surface.unwrap(), fixed)
    }
}
/// Kenar en çok iki üçgenin; dış halka sayısı 1'den çoksa delik ya da kopuk parça vardır.
fn sound(s: &Surface) {
    let mut n: HashMap<[u32; 2], u32> = HashMap::new();
    s.tri
        .iter()
        .flat_map(|t| (0..3).map(|j| [t[j].min(t[(j + 1) % 3]), t[j].max(t[(j + 1) % 3])]))
        .for_each(|e| *n.entry(e).or_default() += 1);
    assert!(n.values().all(|c| *c <= 2));
    assert!((0..s.tri.len()).all(|t| s.area2(t) > 0.0));
}
/// Halkaların işaretli alanları toplamı üçgenlerin alanıysa örtüşme ve kayıp yoktur; ters yönlü halka deliktir.
fn holes(s: &Surface) -> usize {
    let area = |r: &Vec<[f64; 2]>| {
        let o = r[0];
        (0..r.len())
            .map(|i| [r[i], r[(i + 1) % r.len()]])
            .map(|[a, b]| (a[0] - o[0]) * (b[1] - o[1]) - (b[0] - o[0]) * (a[1] - o[1]))
            .sum::<f64>()
            / 2.0
    };
    let a: Vec<f64> = shape::outlines(s).iter().map(area).collect();
    close(a.iter().sum(), s.plan_area(), 1e-6 * s.plan_area(), "sınırın alanı");
    a.iter().filter(|a| **a < 0.0).count()
}

#[test]
fn a_hundred_random_surfaces_never_get_a_hole() {
    let mut r = Random(3);
    for k in 0..100 {
        let (s, fixed) = r.surface(60 + 3 * k);
        let (t, fixes) = repair(&s, &fixed, &Options { long: 60.0, ..Default::default() });
        sound(&t);
        assert_eq!(holes(&t), 0, "yüzey {k}");
        // kırık hat yerinde: budanmadıysa iki ucu hâlâ bir kenardır
        let kept = |f: &Fix| matches!(f, Fix::Trim(_) | Fix::Remove(_));
        if !fixes.iter().any(kept) {
            let n = t.tri.iter().flat_map(|c| (0..3).map(move |j| (c[j], c[(j + 1) % 3]))).filter(|e| fixed.edge(&t, e.0, e.1)).count();
            assert!(n >= 4);
        }
        // ölçü noktalarının kotu değişmez
        let z: HashMap<[u64; 2], f64> = (0..s.x.len()).map(|v| ([s.x[v].to_bits(), s.y[v].to_bits()], s.z[v])).collect();
        let made = fixes.iter().filter(|f| matches!(f, Fix::Add(_))).count();
        let same = (0..t.x.len()).filter(|v| z.get(&[t.x[*v].to_bits(), t.y[*v].to_bits()]) == Some(&t.z[*v])).count();
        assert!(same + made >= t.x.len());
    }
}

fn grid(n: usize, step: f64, z: impl Fn(f64, f64) -> f64) -> Surface {
    let p: Vec<[f64; 3]> = (0..n * n).map(|k| ((k % n) as f64 * step, (k / n) as f64 * step)).map(|(x, y)| [x, y, z(x, y)]).collect();
    build(&p, &[], None, 0.0, "z").surface.unwrap()
}

#[test]
fn clipping_is_exact() {
    let s = grid(21, 5.0, |x, y| 100.0 + 0.1 * x + 0.002 * y * y);
    let ring = [[12.0, 7.0], [80.0, 15.0], [60.0, 50.0], [90.0, 92.0], [20.0, 70.0]];
    let area = 0.5 * (0..5).map(|i| ring[i][0] * ring[(i + 1) % 5][1] - ring[(i + 1) % 5][0] * ring[i][1]).sum::<f64>();
    let (inside, outside) = (shape::clip(&s, &ring, true), shape::clip(&s, &ring, false));
    close(inside.plan_area(), area, 1e-6, "iç alan");
    close(outside.plan_area(), 10_000.0 - area, 1e-6, "dış alan");
    assert_eq!((holes(&inside), holes(&outside)), (0, 1));
    for part in [&inside, &outside] {
        sound(part);
        let v = prism::volume(&tin(&s), prism::Design::Surface(&tin(part)), None);
        close(v.cut + v.fill, 0.0, 1e-6, "geometri değişmez");
    }
    // köşesi ve kenarı ızgaraya oturan sınır
    let b = shape::clip(&s, &[[10.0, 10.0], [50.0, 10.0], [50.0, 50.0], [10.0, 50.0]], true);
    close(b.plan_area(), 1600.0, 1e-9, "ızgaraya oturan");
    sound(&b);
}

#[test]
fn pasting_replaces_only_the_overlap() {
    let base = grid(11, 10.0, |_, _| 100.0);
    let top = shape::raise(&shape::clip(&grid(5, 10.0, |_, _| 100.0), &[[3.0, 3.0], [33.0, 7.0], [25.0, 31.0]], true), 2.0, &[]);
    let both = shape::paste(&base, &top);
    close(both.plan_area(), 10_000.0, 1e-6, "alan");
    let v = prism::volume(&tin(&both), prism::Design::Surface(&tin(&base)), None);
    close(v.cut, 2.0 * top.plan_area(), 1e-6, "kazı");
}

#[test]
fn inserting_moving_and_filling() {
    let s = grid(6, 10.0, |x, _| 100.0 + x / 10.0);
    let none = Fixed::default();
    for p in [[13.0, 17.0, 103.0], [25.0, 20.0, 99.0], [0.0, 25.0, 100.0]] {
        for settle in [false, true] {
            let t = shape::insert(&s, p, &none, settle).unwrap();
            sound(&t);
            close(t.plan_area(), 2500.0, 1e-9, "alan");
            assert_eq!(t.x.len(), s.x.len() + 1);
            close(tin(&t).z_at(p[0], p[1]), p[2], 1e-9, "kot");
        }
    }
    assert!(shape::insert(&s, [10.0, 10.0, 1.0], &none, true).is_none() && shape::insert(&s, [-5.0, 10.0, 1.0], &none, true).is_none());
    let v = (0..s.x.len()).find(|v| [s.x[*v], s.y[*v]] == [20.0, 20.0]).unwrap();
    // az ve çok (üçgenleri ters çevirecek kadar) taşıma
    for to in [[22.0, 21.0, 105.0], [43.0, 38.0, 105.0]] {
        let t = shape::relocate(&s, v, to, &none).unwrap();
        sound(&t);
        close(t.plan_area(), 2500.0, 1e-9, "alan");
        close(tin(&t).z_at(to[0], to[1]), 105.0, 1e-9, "kot");
    }
    let t = 7;
    let c = s.tri[t].map(|v| [s.x[v as usize], s.y[v as usize]]);
    assert!(shape::fill(&s, c, 1.0).is_none(), "dolu yer");
    let open = s.keep(|k| k != t);
    let back = shape::fill(&open, [c[1], c[0], c[2]], 1.0).unwrap();
    close(back.plan_area(), 2500.0, 1e-9, "delik kapandı");
}

#[test]
fn simplifying_keeps_the_given_tolerance() {
    let s = grid(41, 5.0, |x, y| 100.0 + 4.0 * (x / 30.0).sin() + 3.0 * (y / 45.0).cos());
    let (t, far) = shape::simplify(&s, 0.10, &Fixed::default()).unwrap();
    assert!(far <= 0.10 && far > 0.02, "{far}");
    assert!(t.tri.len() * 2 < s.tri.len(), "{} → {}", s.tri.len(), t.tri.len());
    close(t.plan_area(), s.plan_area(), 1e-6, "alan");
    sound(&t);
    let (a, b) = (tin(&s), tin(&t));
    for k in 0..4000 {
        let (x, y) = (200.0 * ((k * 7919) % 4001) as f64 / 4001.0, 200.0 * ((k * 104_729) % 3989) as f64 / 3989.0);
        assert!((a.z_at(x, y) - b.z_at(x, y)).abs() <= 0.10 + 1e-9);
    }
}

fn meet(a: [[f64; 2]; 2], b: [[f64; 2]; 2]) -> bool {
    let c = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    c(a[0], a[1], b[0]) * c(a[0], a[1], b[1]) < 0.0 && c(b[0], b[1], a[0]) * c(b[0], b[1], a[1]) < 0.0
}
#[test]
fn smooth_contours_do_not_cross() {
    let s = grid(16, 10.0, |x, y| 100.0 + 6.0 * (x / 17.0).sin() * (y / 13.0).cos());
    let t = tin(&s);
    let raw = analysis::contours(&t, 0.5, 100_000);
    let soft = shape::smooth(&t, &raw, 0.5, 3);
    assert!(soft.iter().map(|c| c.points.len()).sum::<usize>() > 2 * raw.iter().map(|c| c.points.len()).sum::<usize>());
    for (i, a) in soft.iter().enumerate() {
        for b in soft[i + 1..].iter().filter(|b| b.level != a.level) {
            for p in a.points.windows(2) {
                assert!(!b.points.windows(2).any(|q| meet([p[0], p[1]], [q[0], q[1]])), "{} × {}", a.level, b.level);
            }
        }
    }
}

#[test]
fn water_runs_down() {
    // eğik düzlem: en dik iniş düz çizgidir
    let t = tin(&grid(11, 10.0, |x, y| 200.0 - 0.3 * x - 0.4 * y));
    let p = shape::descend(&t, 12.0, 15.0);
    let e = p.last().unwrap();
    close(e[1], 100.0, 1e-6, "çıkış");
    close(e[0], 12.0 + 85.0 * 0.75, 1e-6, "doğrultu");
    // vadi: önce yamaçtan inip dere boyunca akar, çanakta dibinde durur
    let t = tin(&grid(11, 10.0, |x, y| 100.0 + (x - 50.0).abs() * 0.5 - 0.1 * y));
    let e = *shape::descend(&t, 22.0, 15.0).last().unwrap();
    close(e[0], 50.0, 1e-6, "dere");
    close(e[1], 100.0, 1e-6, "çıkış");
    let t = tin(&grid(11, 10.0, |x, y| ((x - 50.0).powi(2) + (y - 50.0).powi(2)) / 100.0));
    let path = shape::descend(&t, 3.0, 88.0);
    assert!(path.windows(2).all(|w| w[1][2] <= w[0][2] + 1e-9));
    close(path.last().unwrap()[2], 0.0, 1e-9, "çanağın dibi");
    assert!(shape::descend(&t, -1.0, 0.0).is_empty());
}

#[test]
fn flips_are_found_by_place() {
    let s = grid(8, 10.0, |x, y| x * y / 100.0);
    let mut m = Mesh::new(s.clone());
    let e = (0..3 * s.tri.len()).find(|e| Mesh::new(s.clone()).flip(*e).is_some()).unwrap();
    let at = m.middle(e);
    assert_eq!(m.flip_at(&[at, [-50.0, 0.0]], 0.005), [true, false]);
    assert_eq!(m.flip_at(&[at], 0.005), [true], "geri çevirme aynı yerdedir");
    let sorted = |s: &Surface| {
        let mut t: Vec<[u32; 3]> = s
            .tri
            .iter()
            .map(|t| {
                let mut t = *t;
                t.sort_unstable();
                t
            })
            .collect();
        t.sort_unstable();
        t
    };
    assert_eq!(sorted(&m.s), sorted(&s));
}
