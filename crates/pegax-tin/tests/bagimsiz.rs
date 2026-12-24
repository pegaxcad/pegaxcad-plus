//! Hakemden bağımsız denetim: kesin yüklemler, kapalı formüller ve elle hesaplanan değerler.

use pegax_geom::predicates::{incircle, orient2d};
use pegax_tin::surface::{self, build, Surface};
use pegax_tin::{analysis, Tin};
use std::collections::HashMap;

/// Tekrarlanabilir sözde rastgele sayılar (splitmix64), [0, 1).
fn random(seed: u64) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z = (s ^ (s >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Dalgalı arazi, ITRF büyüklüğünde koordinatlar.
fn terrain(n: usize, size: f64, seed: u64) -> Vec<[f64; 3]> {
    use pegax_geom::math::{cos, sin};
    let mut r = random(seed);
    let mut point = || (r() * size, r() * size);
    let height = |x: f64, y: f64| 100.0 + 8.0 * sin(x / 40.0) + 5.0 * cos(y / 25.0) + 0.02 * x;
    (0..n).map(|_| point()).map(|(x, y)| [434_000.0 + x, 4_188_000.0 + y, height(x, y)]).collect()
}

fn surface_of(p: &[[f64; 3]], breaks: &[[usize; 2]]) -> Surface {
    build(p, breaks, None, 0.0, "zemin").surface.expect("yüzey kurulmalı")
}

/// Kenar → karşı köşeler; her kenar en çok iki üçgende.
fn edges(s: &Surface) -> HashMap<(u32, u32), Vec<u32>> {
    let mut m: HashMap<_, Vec<u32>> = HashMap::new();
    for t in &s.tri {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            m.entry((a.min(b), a.max(b))).or_default().push(t[(k + 2) % 3]);
        }
    }
    assert!(m.values().all(|v| v.len() <= 2), "üçten çok üçgenin paylaştığı kenar");
    m
}

fn hull_area(p: &[[f64; 3]]) -> f64 {
    let mut q: Vec<[f64; 2]> = p.iter().map(|p| [p[0], p[1]]).collect();
    q.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let half = |it: &mut dyn Iterator<Item = &[f64; 2]>| {
        let mut h: Vec<[f64; 2]> = vec![];
        for p in it {
            while h.len() > 1 && orient2d(h[h.len() - 2], h[h.len() - 1], *p) <= 0.0 {
                h.pop();
            }
            h.push(*p);
        }
        h.pop();
        h
    };
    let mut h = half(&mut q.iter());
    h.extend(half(&mut q.iter().rev()));
    let o = h[0];
    h.windows(2).map(|w| ((w[0][0] - o[0]) * (w[1][1] - o[1]) - (w[1][0] - o[0]) * (w[0][1] - o[1])) / 2.0).sum()
}

#[test]
fn triangulation_is_delaunay_and_covers_the_hull() {
    for (n, seed) in [(10, 1), (500, 2), (20_000, 3)] {
        let p = terrain(n, 1000.0, seed);
        let s = surface_of(&p, &[]);
        let at = |v: u32| [s.x[v as usize], s.y[v as usize]];
        assert!(s.tri.iter().all(|t| orient2d(at(t[0]), at(t[1]), at(t[2])) > 0.0));
        assert!((s.plan_area() - hull_area(&p)).abs() < 1e-3, "{} {}", s.plan_area(), hull_area(&p));
        // yerel Delaunay koşulu her iç kenarda sağlanıyorsa üçgenleme Delaunay'dır; ±1 µm sarsıntı kadar pay
        for (&(a, b), opposite) in edges(&s).iter().filter(|e| e.1.len() == 2) {
            let (a, b, c, d) = (at(a), at(b), at(opposite[0]), at(opposite[1]));
            let (a, b) = if orient2d(a, b, c) > 0.0 { (a, b) } else { (b, a) };
            if incircle(a, b, c, d) > 0.0 {
                // çember merkezinden uzaklıkların farkı
                let r = circle_excess(a, b, c, d);
                assert!(r < 1e-3, "Delaunay değil: {r}");
            }
        }
    }
}

/// d'nin abc çemberinin içine girme derinliği.
fn circle_excess(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    let r = |p: [f64; 2]| [p[0] - a[0], p[1] - a[1]];
    let (b, c, d) = (r(b), r(c), r(d));
    let k = 0.5 / (b[0] * c[1] - b[1] * c[0]);
    let (bb, cc) = (b[0] * b[0] + b[1] * b[1], c[0] * c[0] + c[1] * c[1]);
    let o = [(c[1] * bb - b[1] * cc) * k, (b[0] * cc - c[0] * bb) * k];
    (o[0] * o[0] + o[1] * o[1]).sqrt() - ((d[0] - o[0]).powi(2) + (d[1] - o[1]).powi(2)).sqrt()
}

#[test]
fn breaklines_become_edges() {
    let mut p = terrain(3000, 500.0, 5);
    // kesişmeyen üç hat: noktaların arasından geçen paralel şev çizgileri
    let first = p.len();
    for row in 0..3 {
        p.extend((0..6).map(|i| [434_020.0 + 90.0 * i as f64, 4_188_100.0 + 130.0 * row as f64 + 7.0 * i as f64, 90.0]));
    }
    let lines: Vec<[usize; 2]> = (0..3).flat_map(|r| (0..5).map(move |i| [first + 6 * r + i, first + 6 * r + i + 1])).collect();
    let r = build(&p, &lines, None, 0.0, "zemin");
    let s = r.surface.unwrap();
    assert_eq!((r.failed_breaklines, r.used, r.duplicates), (0, p.len(), 0));
    let e = edges(&s);
    assert!(lines.iter().all(|[a, b]| e.contains_key(&(*a.min(b) as u32, *a.max(b) as u32))));
    assert!((s.plan_area() - hull_area(&p)).abs() < 1e-3);
    // hat boyunca kot sabit: yüzey kırıklığı izliyor
    let t = Tin::new(s.to_tin().unwrap());
    let path: Vec<[f64; 2]> = (first..first + 6).map(|i| [p[i][0], p[i][1]]).collect();
    let line = analysis::profile(&t, &path, 0.5);
    assert!(line.z.iter().all(|z| (z - 90.0).abs() < 1e-6));
}

#[test]
fn plane_gives_exact_slope_aspect_and_height() {
    // z = 50 + 0.03x + 0.04y: eğim %5; aşağı yön (−3, −4), kuzeyden saat yönünde 240.97 grad
    let p: Vec<[f64; 3]> =
        terrain(400, 200.0, 9).into_iter().map(|[x, y, _]| [x, y, 50.0 + 0.03 * (x - 434_000.0) + 0.04 * (y - 4_188_000.0)]).collect();
    let t = Tin::new(surface_of(&p, &[]).to_tin().unwrap());
    for k in 0..t.m.triangle_count() {
        if t.m.plan_area_of(k) > 0.1 {
            let [slope, aspect] = t.m.slope_at(k);
            assert!((slope - 5.0).abs() < 1e-5 && (aspect - 240.966_552_939_826_7).abs() < 1e-4, "{slope} {aspect}");
        }
    }
    let z = t.z_at(434_100.0, 4_188_100.0);
    assert!((z - 57.0).abs() < 1e-7, "{z}");
    assert!(t.z_at(433_000.0, 4_188_100.0).is_nan());
    let areas = analysis::slope_areas(&t.m);
    assert!((areas.iter().sum::<f64>() - t.m.plan_area()).abs() < 1e-6);
}

/// 100 × 100 taban, ortası 30 m yüksek piramit.
fn pyramid() -> Tin {
    let p = [[0.0, 0.0, 0.0], [100.0, 0.0, 0.0], [100.0, 100.0, 0.0], [0.0, 100.0, 0.0], [50.0, 50.0, 30.0]];
    Tin::new(surface_of(&p, &[]).to_tin().unwrap())
}

#[test]
fn pyramid_volume_contours_and_flow() {
    let t = pyramid();
    // V = A·h/3; h/2 kotunun üstünde kalan küçük piramit V/8
    let v = analysis::volume(&t, |_, _| 0.0, None, analysis::MAX_CELLS);
    assert!((v.cut - 100_000.0).abs() < 2.0 && v.fill == 0.0, "{v:?}");
    let v = analysis::volume(&t, |_, _| 15.0, None, analysis::MAX_CELLS);
    assert!((v.cut - 12_500.0).abs() < 2.0 && (v.fill - 62_500.0).abs() < 2.0, "{v:?}");
    assert!((v.cut_area - 2500.0).abs() < 25.0 && (v.area - 10_000.0).abs() < 1e-6);
    let square = [[0.0, 0.0], [50.0, 0.0], [50.0, 50.0], [0.0, 50.0]];
    let v = analysis::volume(&t, |_, _| 0.0, Some(&square), analysis::MAX_CELLS);
    assert!((v.cut - 25_000.0).abs() < 2.0, "{v:?}");
    // 15 kotu: kenarı 50 m kapalı kare
    let c = analysis::contours(&t, 15.0, analysis::MAX_SEGMENTS);
    let c = c.iter().find(|c| c.level == 15.0).unwrap();
    assert_eq!(c.points.first(), c.points.last());
    assert!((analysis::path_length(&c.points) - 200.0).abs() < 1e-6 && !c.major);
    // yamaç %60; dört yöne akar, çukur yok
    let (arrows, sinks) = analysis::flow(&t, 100);
    assert!(sinks.is_empty() && arrows.len() == 4 && arrows.iter().all(|a| (a.slope - 60.0).abs() < 1e-6));
    // ters piramidin dibi çukur
    let mut m = t.m.clone();
    m.z.iter_mut().for_each(|z| *z = 30.0 - *z);
    assert_eq!(analysis::flow(&Tin::new(m), 100).1, [[50.0, 50.0, 0.0]]);
}

/// Üçgen ile yatay düzlem arasındaki kazı ve dolgu, kapalı formülle.
fn prism(z: [f64; 3], area: f64, level: f64) -> [f64; 2] {
    let mut d = z.map(|z| z - level);
    d.sort_by(f64::total_cmp);
    let net = area * (d[0] + d[1] + d[2]) / 3.0;
    let tip = |h: f64, p: f64, q: f64| area * h.abs().powi(3) / (3.0 * (h - p).abs() * (h - q).abs());
    let cut = if d[0] >= 0.0 {
        net
    } else if d[2] <= 0.0 {
        0.0
    } else if d[1] <= 0.0 {
        tip(d[2], d[0], d[1])
    } else {
        net + tip(d[0], d[1], d[2])
    };
    [cut, cut - net]
}

#[test]
fn grid_volume_matches_exact_prisms() {
    let t = Tin::new(surface_of(&terrain(4000, 400.0, 11), &[]).to_tin().unwrap());
    for level in [98.0, 104.0, 110.0] {
        let exact = (0..t.m.triangle_count()).fold([0.0; 2], |s, k| {
            let v = prism(t.m.corners(k).map(|v| t.m.z[v]), t.m.plan_area_of(k), level);
            [s[0] + v[0], s[1] + v[1]]
        });
        let v = analysis::volume(&t, |_, _| level, None, analysis::MAX_CELLS);
        let total = exact[0] + exact[1];
        assert!((v.cut - exact[0]).abs() < 1e-3 * total && (v.fill - exact[1]).abs() < 1e-3 * total, "{v:?} {exact:?}");
    }
}

#[test]
fn contours_lie_on_the_surface() {
    let t = Tin::new(surface_of(&terrain(5000, 400.0, 13), &[]).to_tin().unwrap());
    let c = analysis::contours(&t, 1.0, analysis::MAX_SEGMENTS);
    assert!(c.windows(2).all(|w| w[0].level <= w[1].level));
    let mut inside = 0;
    for l in &c {
        assert_eq!(l.major, l.level % 5.0 == 0.0);
        for p in &l.points {
            let z = t.z_at(p[0], p[1]);
            if !z.is_nan() {
                inside += 1;
                assert!((z - l.level).abs() < 1e-5, "{z} {}", l.level);
            }
        }
        // uçlar ya birleşir ya model sınırındadır: iç yerde kopuk eğri olmaz
        let (a, b) = (l.points[0], l.points[l.points.len() - 1]);
        if a != b {
            for p in [a, b] {
                let near = [[0.02, 0.0], [-0.02, 0.0], [0.0, 0.02], [0.0, -0.02]];
                assert!(near.iter().any(|d| t.z_at(p[0] + d[0], p[1] + d[1]).is_nan()), "eğri ortada kopmuş: {p:?}");
            }
        }
    }
    assert!(inside > 5000);
}

/// Düz zeminde eşik 0,30 m: 0,305 m'lik sivrilik ve 0,4 m'lik çukur bulunur, 0,295 m'lik bulunmaz.
#[test]
fn spikes_are_found_above_the_threshold() {
    let mut p: Vec<[f64; 3]> = (0..400).map(|i| [(i % 20) as f64 * 5.0, (i / 20) as f64 * 5.0, 10.0]).collect();
    for (v, dz) in [(105, 0.305), (205, -0.4), (310, 0.295)] {
        p[v][2] += dz;
    }
    let q = surface::inspect(&surface_of(&p, &[]), surface::LONG_FACTOR, surface::MIN_ANGLE_DEG);
    // üçgenleme sonrası sıfır alanlılar atılırsa köşeler yeniden sıralanır: yer üstünden denetlenir
    let s = surface_of(&p, &[]);
    let mut found: Vec<[f64; 3]> = q.spikes.iter().map(|v| [s.x[*v], s.y[*v], s.z[*v]]).collect();
    found.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert_eq!(found, [p[105], p[205]]);
    assert!(q.thin.is_empty() && q.steep.is_empty() && q.long_edge.is_empty() && !q.flat.is_empty());
}

#[test]
fn hostile_numbers_do_not_hang() {
    let p: Vec<[f64; 3]> = terrain(50, 10.0, 17);
    for extra in [[1e300, 1e300, 1.0], [-1e300, 5.0, 1.0], [f64::INFINITY, 0.0, 0.0], [434_000.0, 4_188_000.0, 1e300], [1e15, 1e15, 0.0]] {
        let mut q = p.clone();
        q.push(extra);
        let r = build(&q, &[[50, 0], [3, 50], [7, 9]], None, 0.0, "x");
        let Some(m) = r.surface.as_ref().and_then(Surface::to_tin) else { continue };
        surface::inspect(r.surface.as_ref().unwrap(), 6.0, 3.0);
        let t = Tin::new(m);
        for interval in [1.0, 1e-300, f64::NAN, f64::INFINITY, -1.0] {
            analysis::contours(&t, interval, 10_000);
        }
        analysis::volume(&t, |_, _| 0.0, None, 10_000);
        analysis::flow(&t, 100);
        analysis::profile(&t, &[[0.0, 0.0], [1e6, 1e6]], 0.0);
    }
}
