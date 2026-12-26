//! Basınçlı şebeke: EPANET 2.2 (`referans/epanet_ornek.py`) ve yayımlanmış iki halkalı şebeke (Alperovits ve Shamir 1977).

use pegax_pipe::pressure::{design, friction, solve, velocity, Fault, Law, Link, Node, Pipe};

fn number(s: &str) -> f64 {
    s.parse().unwrap()
}

#[test]
fn same_as_epanet() {
    let text = include_str!("epanet.txt");
    let mut count = 0;
    for net in text.split("ag ").skip(1) {
        let (law, rest) = net.split_once('\n').unwrap();
        let law = if law.trim() == "H-W" { Law::HazenWilliams } else { Law::DarcyWeisbach };
        let (mut nodes, mut heads, mut pipes, mut flows) = (vec![], vec![], vec![], vec![]);
        for l in rest.lines() {
            let w: Vec<&str> = l.split_whitespace().collect();
            let at = |i: usize| w[i].parse::<usize>().unwrap();
            match w[0] {
                "dugum" => {
                    nodes.push(Node { demand: number(w[1]), fixed: w[2].parse().ok() });
                    heads.push(number(w[3]));
                }
                "boru" => {
                    let link = Link::Pipe { length: number(w[3]), d: number(w[4]), rough: number(w[5]), minor: number(w[6]) };
                    pipes.push(Pipe { a: at(1), b: at(2), link });
                    flows.push(number(w[7]));
                }
                _ => {
                    pipes.push(Pipe { a: at(1), b: at(2), link: Link::Pump { q: number(w[3]), head: number(w[4]) } });
                    flows.push(number(w[5]));
                }
            }
        }
        let s = solve(&nodes, &pipes, law).unwrap();
        // EPANET, debilerin toplam değişimi toplam debinin 1e-5'ine inince durur (daha küçüğüne izin vermez)
        let total: f64 = flows.iter().map(|q| q.abs()).sum();
        let head = s.head.iter().zip(&heads).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        let flow = s.q.iter().zip(&flows).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        // Darcy–Weisbach'ta EPANET'in g'si 32,2 ft/s²'dir (9,81456): kayıplar on binde 5 ayrılır
        let most = if law == Law::HazenWilliams { 0.001 } else { 0.005 };
        assert!(head < most && flow < 2e-5 * total, "{law:?} {head} {flow}");
        // düğümde süreklilik
        for (i, n) in nodes.iter().enumerate().filter(|n| n.1.fixed.is_none()) {
            let sum: f64 = pipes
                .iter()
                .zip(&s.q)
                .map(|(p, q)| {
                    if p.b == i {
                        *q
                    } else if p.a == i {
                        -q
                    } else {
                        0.0
                    }
                })
                .sum();
            assert!((sum - n.demand).abs() < 1e-10);
        }
        count += 1;
    }
    assert_eq!(count, 4);
}

/// Alperovits ve Shamir'in şebekesi; çaplar ve basınçlar Zhou, Gao ve Yang (arXiv:1304.7622) Çizelge V ve VI.
fn two_loops(inches: [f64; 8]) -> (Vec<Node>, [f64; 7], Vec<Pipe>) {
    let ground = [210.0, 150.0, 160.0, 155.0, 150.0, 165.0, 160.0];
    let demand = [0.0, 100.0, 100.0, 120.0, 270.0, 330.0, 200.0];
    let nodes = (0..7).map(|i| Node { demand: demand[i] / 3600.0, fixed: (i == 0).then_some(210.0) }).collect();
    let ends = [[0, 1], [1, 2], [1, 3], [3, 4], [3, 5], [5, 6], [2, 4], [6, 4]];
    let link = |i: f64| Link::Pipe { length: 1000.0, d: i * 0.0254, rough: 130.0, minor: 0.0 };
    (nodes, ground, ends.iter().zip(inches).map(|([a, b], i)| Pipe { a: *a, b: *b, link: link(i) }).collect())
}
#[test]
fn published_two_loop_network() {
    let (nodes, ground, pipes) = two_loops([18.0, 10.0, 16.0, 4.0, 16.0, 10.0, 10.0, 1.0]);
    let s = solve(&nodes, &pipes, Law::HazenWilliams).unwrap();
    for (i, want) in [53.24, 30.49, 43.44, 33.78, 30.43, 30.54].into_iter().enumerate() {
        let got = s.head[i + 1] - ground[i + 1];
        assert!((got - want).abs() < 0.05, "{i} {got} {want}");
    }
    // çap önerisi: 30 m basınç; ayrı ayrı küçültülen her boru bir koşulu bozar ya da en küçük çaptadır
    let sizes: Vec<f64> = [1.0, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0, 22.0, 24.0].map(|i| i * 0.0254).to_vec();
    let (p, s) = design(&nodes, &ground, &pipes, Law::HazenWilliams, &[true; 8], &sizes, [3.0, 30.0]).unwrap();
    assert!((1..7).all(|i| s.head[i] - ground[i] >= 30.0));
    let price = [2.0, 5.0, 8.0, 11.0, 16.0, 23.0, 32.0, 50.0, 60.0, 90.0, 130.0, 170.0, 300.0, 550.0];
    let cost: f64 = p
        .iter()
        .zip(&s.q)
        .map(|(p, q)| {
            let Link::Pipe { d, length, .. } = p.link else { panic!() };
            assert!(velocity(*q, d) <= 3.0);
            price[sizes.iter().position(|v| *v == d).unwrap()] * length
        })
        .sum();
    // bilinen en iyi 419 000; öneri bundan ucuz olamaz, çok da pahalı olmamalı
    assert!((418_999.0..600_000.0).contains(&cost), "{cost}");
}

#[test]
fn friction_factor() {
    // Colebrook–White ile (yinelemeli) karşılaştırma: Swamee–Jain %3 içinde
    for (re, k) in [(5e3, 1e-3), (1e5, 1e-4), (1e6, 1e-3), (1e7, 1e-5)] {
        let mut f: f64 = 0.02;
        for _ in 0..50 {
            f = (-2.0 * (k / 3.7 + 2.51 / (re * f.sqrt())).log10()).powi(-2);
        }
        assert!((friction(re, k) / f - 1.0).abs() < 0.03, "{re} {k} {} {f}", friction(re, k));
    }
    // geçiş bölgesi iki ucunda da süreklidir
    for k in [1e-5, 1e-3, 1e-2] {
        assert!((friction(1999.999, k) - friction(2000.0, k)).abs() < 2e-5);
        assert!((friction(3999.999, k) - friction(4000.0, k)).abs() < 2e-5);
    }
}

#[test]
fn faults() {
    let link = Link::Pipe { length: 100.0, d: 0.1, rough: 130.0, minor: 0.0 };
    let tank = Node { fixed: Some(50.0), ..Default::default() };
    let nodes = [tank, Node { demand: 0.001, ..Default::default() }, Node::default()];
    let pipe = |a, b| Pipe { a, b, link };
    assert_eq!(solve(&nodes, &[pipe(0, 1)], Law::HazenWilliams), Err(Fault::Unsupplied(2)));
    assert_eq!(solve(&nodes, &[pipe(0, 0)], Law::HazenWilliams), Err(Fault::Invalid));
    // yüksüz uçta akış ve kayıp yok
    let s = solve(&nodes, &[pipe(0, 1), pipe(1, 2)], Law::HazenWilliams).unwrap();
    assert!(s.q[1].abs() < 1e-9 && (s.head[1] - s.head[2]).abs() < 1e-9);
    // pompa geri akıtmaz: karşı depo, kapalı vana yükünden (4/3·10) yüksekte
    let high = Node { fixed: Some(70.0), ..Default::default() };
    let s = solve(
        &[tank, Node::default(), high],
        &[Pipe { a: 0, b: 1, link: Link::Pump { q: 0.01, head: 10.0 } }, pipe(1, 2)],
        Law::DarcyWeisbach,
    )
    .unwrap();
    assert!(s.q[0].abs() < 1e-4 && (s.head[1] - 70.0).abs() < 0.01, "{s:?}");
}
