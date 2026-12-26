//! Serbest yüzeyli şebeke: elle kurulabilen örnekler ve rastgele ağda değişmezler.

use pegax_pipe::flow::{full_flow, rational, ratios, Rain};
use pegax_pipe::gravity::{design, routes, trench, Manhole, Pipe, Reach, Rules, Trench};

fn rules() -> Rules {
    let sizes = [0.3, 0.4, 0.5, 0.6, 0.8, 1.0, 1.2, 1.6, 2.0].to_vec();
    Rules { sizes, fill: 0.5, speed: [0.5, 3.5], cover: 2.7, depth: 6.0, n: 0.013, slopes: None, outer: 1.0, drop: 0.0 }
}
const TRENCH: Trench = Trench { side: 0.3, width: 0.8, bed: 0.1, sand: 0.3, rock: 2.5, shore: 1.5, paving: 0.5, outer: 1.0 };
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} {b}");
}
fn chain(ground: &[f64], length: f64) -> (Vec<Manhole>, Vec<Reach>) {
    let nodes = ground.iter().map(|g| Manhole { ground: *g, ..Default::default() }).collect();
    (nodes, (1..ground.len()).map(|i| Reach { a: i - 1, b: i, length, ..Default::default() }).collect())
}
fn run(n: &[Manhole], r: &[Reach], rules: &Rules) -> Vec<Pipe> {
    design(n, r, &routes(n, r, &[]), rules, None)
}

#[test]
fn follows_the_ground_between_the_limits() {
    // %1; sonra 1:300'den yatık, sonra ters, sonra 1:15'ten dik
    let (n, mut r) = chain(&[100.0, 99.0, 98.9, 99.4, 80.0], 100.0);
    r[0].q = 0.005;
    let p = run(&n, &r, &rules());
    near(p[0].slope, 0.01);
    near(p[0].up, 97.0);
    near(p[0].down, 96.0);
    near(p[1].slope, 1.0 / 300.0);
    near(p[1].up, 96.0);
    near(p[2].slope, 1.0 / 300.0);
    near(p[2].down, 96.0 - 2.0 / 3.0);
    // şütlü baca: boru sonda örtü sınırında, başında en büyük eğimle düşürülür
    near(p[3].slope, 1.0 / 15.0);
    near(p[3].down, 77.0);
    near(p[3].up, 77.0 + 100.0 / 15.0);
    assert!(p[3].up < p[2].down && p[3].flags.deep && !p[2].flags.deep);
    assert!(p.iter().all(|p| p.q == 0.005 && p.d == 0.3));
}

#[test]
fn a_dip_between_manholes_keeps_its_cover() {
    let (n, mut r) = chain(&[100.0, 99.0], 100.0);
    r[0].ground = vec![[0.5, 98.0]];
    // çukurun altındaki tepe 95,3; en küçük eğim 1:300 ile sonda 95,3 − 1/6
    for flip in [false, true] {
        let mut r = r.clone();
        if flip {
            (r[0].a, r[0].b) = (1, 0);
        }
        let p = &run(&n, &r, &rules())[0];
        assert_eq!(p.back, flip);
        near(p.slope, 1.0 / 300.0);
        near(p.up, 95.0 + 1.0 / 6.0);
        // hendek: iki yamuk (4,8333 + 3 ve 3 + 4,1667)/2·50, yatak 0,1; genişlik 0,3 + 2·0,3
        let t = trench(p, &r[0], &n, &TRENCH);
        let (cut, bore) = (t.cut, t.bore);
        near(cut, ((4.833_333_333 + 3.0) * 25.0 + (3.0 + 4.166_666_667) * 25.0 + 10.0) * 0.9);
        near(bore, 0.0225 * std::f64::consts::PI * 100.0);
    }
}

#[test]
fn diameter_and_speed() {
    // Ø300 yarı dolu, ‰10: 48,36 L/s
    let half = full_flow(0.3, 0.01, 0.013) / 2.0;
    let (n, mut r) = chain(&[100.0, 99.0, 98.0], 100.0);
    r[0].q = half * 0.999;
    r[1].q = half * 0.002;
    let p = run(&n, &r, &rules());
    assert_eq!([p[0].d, p[1].d], [0.3, 0.4]);
    assert!((p[0].fill - 0.5).abs() < 1e-3);
    // tepeler eşlenir: büyüyen boru çap farkı kadar aşağıda
    near(p[1].up + 0.4, p[0].down + 0.3);
    // elle verilen çap ve eğim korunur, sığmayınca söylenir
    r[1].d = Some(0.3);
    r[1].slope = Some(0.002);
    let p = run(&n, &r, &rules());
    assert_eq!([p[1].d, p[1].slope], [0.3, 0.002]);
    assert!(p[1].flags.over && p[1].flags.slope && !p[0].flags.over);
    // dik yerde hız sınırı eğimi belirler: 3,5 m/s
    let (n, mut r) = chain(&[100.0, 88.0], 100.0);
    r[0].q = 0.1;
    let p = &run(&n, &r, &Rules { slopes: Some([0.002, 0.2]), ..rules() })[0];
    near(p.v, 3.5);
    assert!(p.slope < 0.11 && !p.flags.fast);
    near(p.down, 88.0 - 2.7 - p.d);
    // sınırdaki en büyük çapa da sığmayan debi
    let (n, mut r) = chain(&[100.0, 99.9], 100.0);
    r[0].q = 50.0;
    let p = &run(&n, &r, &rules())[0];
    assert!(p.d == 2.0 && p.fill == 1.0 && p.flags.over && p.flags.fast);
}

#[test]
fn rational_method_along_the_longest_path() {
    let i = |t: f64| 500.0 * t.powf(-0.55);
    let rain = Rain::new([5.0, 10.0, 15.0, 30.0].map(|t| [t, i(t)]).to_vec()).unwrap();
    // iki kol birleşir: 0–2 (200 m), 1–2 (100 m), 2–3
    let n: Vec<Manhole> = [102.0, 101.0, 100.0, 99.0].map(|g| Manhole { ground: g, ..Default::default() }).to_vec();
    let reach = |a, b, length, ca| Reach { a, b, length, ca, ..Default::default() };
    let r = [reach(0, 2, 200.0, 1.2), reach(2, 1, 100.0, 0.4), reach(2, 3, 100.0, 0.5)];
    let w = routes(&n, &r, &[3]);
    assert_eq!((w.back, w.outlets), (vec![false, true, false], vec![3]));
    let rules = Rules { cover: 1.2, fill: 0.8, ..rules() };
    let p = design(&n, &r, &routes(&n, &r, &[3]), &rules, Some((&rain, 5.0)));
    near(p[0].q, 1.2 * i(5.0) / 360.0);
    near(p[1].q, 0.4 * i(5.0) / 360.0);
    let t = 5.0 + (200.0 / p[0].v / 60.0).max(100.0 / p[1].v / 60.0);
    near(p[2].time, t);
    near(p[2].q, rational(2.1, i(t)));
    assert!(p[2].q < p[0].q + p[1].q + rational(0.5, i(5.0)));
}

/// Halkalı, inişli çıkışlı rastgele ağ: su kaybolmaz, akış döngüsüz, bütün kurallar sağlanır ya da işaretlenir.
#[test]
fn invariants_of_a_random_network() {
    let mut seed = 7u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let m = 15;
    let mut n: Vec<Manhole> =
        (0..m * m).map(|i| Manhole { ground: 100.0 - (i % m) as f64 * 0.8 + 2.0 * random(), ..Default::default() }).collect();
    n[40].q = 0.01;
    let mut r = vec![];
    for i in 0..m * m {
        for j in [(i % m + 1 < m).then_some(i + 1), (i + m < m * m).then_some(i + m)].into_iter().flatten() {
            if random() < 0.8 {
                let (a, b) = if random() < 0.5 { (i, j) } else { (j, i) };
                let ground = vec![[0.3, 100.0 - (i % m) as f64 * 0.8 + 1.5 * random()]];
                r.push(Reach { a, b, length: 40.0 + 30.0 * random(), q: 0.0005 * random(), ground, ..Default::default() });
            }
        }
    }
    let (w, k) = (routes(&n, &r, &[m - 1]), rules());
    assert_eq!(w.outlets[0], m - 1);
    let p = design(&n, &r, &w, &k, None);
    let arriving: f64 = (0..p.len()).filter(|k| w.outlets.contains(&p[*k].to)).map(|k| p[k].q).sum();
    let given: f64 = r.iter().map(|r| r.q).sum::<f64>() + 0.01;
    assert!((arriving - given).abs() < 1e-12 && r.len() > 300, "{arriving} {given}");
    for (i, (p, r)) in p.iter().zip(&r).enumerate() {
        let g = |t: f64| p.up + p.d - p.slope * r.length * t;
        let mid = if p.back { 0.7 } else { 0.3 };
        assert!(g(0.0) <= n[p.from].ground - k.cover + 1e-6 && g(1.0) <= n[p.to].ground - k.cover + 1e-6, "{i}");
        assert!(g(mid) <= r.ground[0][1] - k.cover + 1e-6, "{i}");
        assert!(!p.flags.slope && !p.flags.over && !p.flags.fast, "{i} {p:?}");
        assert!(p.q <= ratios(0.5)[0] * p.q_full * (1.0 + 1e-6));
        near(p.down, p.up - p.slope * r.length);
    }
    // bacaya gelen, çıkandan yukarıda ve ondan büyük değil
    for (i, next) in w.next.iter().enumerate() {
        let Some(o) = next.map(|k| &p[k]) else { continue };
        assert!(p.iter().filter(|p| p.to == i).all(|p| p.down >= o.up - 1e-6 && p.d <= o.d && p.down + p.d >= o.up + o.d - 1e-6));
    }
}

#[test]
fn trench_quantities_in_closed_form() {
    // derinlik 1 m'den 4 m'ye 30 m'de doğrusal
    let t = Trench { outer: 1.2, ..TRENCH };
    let w = t.works(0.5, &[[0.0, 1.0], [30.0, 4.0]]);
    let b = 0.6 + 0.6;
    near(w.cut, b * 2.5 * 30.0);
    // 2,5 m'nin altı: 15 m boyunca 0'dan 1,5 m'ye üçgen
    near(w.rock, b * 1.5 * 15.0 / 2.0);
    near(w.soil, w.cut - w.rock);
    // 1,5 m'den derin: 25 m boyunca 1,5'ten 4'e, iki yüz
    near(w.shore, 2.0 * (1.5 + 4.0) / 2.0 * 25.0);
    let pipe = std::f64::consts::PI * 0.09 * 30.0;
    near(w.bore, pipe);
    // yatak 0,1 + boru 0,6 + üst 0,3 = 1 m, hendek her yerde en az o kadar
    near(w.sand, b * 1.0 * 30.0 - pipe);
    near(w.cut, w.sand + w.fill + w.bore);
    near(w.paving, 1.7 * 30.0);
    near(t.breadth(0.1), 0.8);
}

#[test]
fn a_given_invert_and_a_line_to_pass_under() {
    let (mut n, mut r) = chain(&[100.0, 99.0, 98.0], 100.0);
    r.iter_mut().for_each(|r| r.q = 0.01);
    let k = Rules { outer: 1.2, drop: 0.02, ..rules() };
    // örtü dış tepeden: 2,7 + 0,3 + 0,03; bacada 2 cm düşü
    let p = run(&n, &r, &k);
    near(p[0].up, 96.97);
    near(p[1].up, 95.95);
    near(p[1].down, 94.97);
    near(p[0].cover, 2.7);
    // elle verilen kot: boru oradan başlar, sonda örtü sınırına iner
    n[1].invert = Some(95.0);
    let p = run(&n, &r, &k);
    near(p[1].up, 95.0);
    near(p[1].slope, 1.0 / 300.0);
    assert_eq!(p[1].flags, Default::default());
    // sığ verilen kot: örtü bozulur, gelen borunun üstünde kalır
    n[1].invert = Some(96.5);
    let p = run(&n, &r, &k);
    near(p[1].cover, 99.0 - 96.83);
    assert!(p[1].flags.cover && p[1].flags.step && !p[0].flags.cover);
    n[1].invert = None;
    // borunun dörtte birinde altından geçilecek hat: dış tepe 95 m'yi aşamaz
    r[0].under = vec![[0.25, 95.0]];
    for flip in [false, true] {
        let mut r = r.clone();
        if flip {
            (r[0].a, r[0].b, r[0].under) = (1, 0, vec![[0.75, 95.0]]);
        }
        let p = run(&n, &r, &k);
        near(p[0].up + 0.33 - 25.0 * p[0].slope, 95.0);
        near(p[0].slope, 1.0 / 300.0);
        assert!(!p[0].flags.clash);
    }
    // gelen boru varken şüt yapılmaz, boru dikleşir: dış tepesi başta 96,28
    r[0].under.clear();
    r[1].under = vec![[0.2, 94.28]];
    let p = run(&n, &r, &k);
    // ‰100 gerekir, sınır 1:15: başı düşürülür
    near(p[1].slope, 1.0 / 15.0);
    near(p[1].up, 94.28 - 0.33 + 20.0 / 15.0);
    r[1].under = vec![[0.5, 94.28]];
    let p = run(&n, &r, &k);
    near(p[1].slope, 2.0 / 50.0);
    near(p[1].up, 95.95);
    r[1].under.clear();
    r[0].under = vec![[0.25, 95.0]];
    n[0].invert = Some(96.0);
    r[0].slope = Some(0.01);
    assert!(run(&n, &r, &k)[0].flags.clash);
}
