//! Tasarlanan yolda görüş mesafesinin bağımsız denetimi: kapalı formüller.

use pegax_calc::alignment::Pi;
use pegax_calc::profile::Pvi;
use pegax_calc::road::{Design, Road};
use pegax_calc::sight::{issues, sight, Built, Sight, EYE, TARGET};
use pegax_tin::{Builder, Tin};

fn plane(z: f64) -> Tin {
    let mut b = Builder::default();
    let p = [[-2000.0, -3000.0, z], [4000.0, -3000.0, z], [4000.0, 3000.0, z], [-2000.0, 3000.0, z]];
    b.add([p[0], p[1], p[2]], 0).unwrap();
    b.add([p[0], p[2], p[3]], 0).unwrap();
    Tin::new(b.build().unwrap())
}

fn seen(r: &Road, t: &Tin) -> (Sight, f64) {
    let d = Design::new(r, |_| vec![]).unwrap();
    let b = Built::new(&d, t);
    (sight(&b, &b.driver()), d.alignment.length)
}

/// Tepe düşey kurbunda S = √(200·K)·(√h₁ + √h₂) (Denklem 3-30, S < L).
#[test]
fn crest_curve_hides_the_road() {
    let t = plane(0.5);
    // 1500'de tepe, eğimler ±%8, L = 16·K
    for (k, limit) in [(9.0, 60.0), (13.0, 75.0), (21.0, 95.0)] {
        let r = Road {
            pis: [0.0, 3000.0].map(|x| Pi { x, y: 0.0, ..Default::default() }).to_vec(),
            pvis: [(0.0, 100.0, None), (1500.0, 220.0, Some(16.0 * k)), (3000.0, 100.0, None)]
                .map(|(s, z, l)| Pvi { s, z, l, ..Default::default() })
                .to_vec(),
            speed: Some(limit), // yalnız aranan uzaklığı belirler
            ..Default::default()
        };
        let (q, _) = seen(&r, &t);
        let want = (200.0 * k).sqrt() * (EYE.sqrt() + TARGET.sqrt());
        assert!(want < 16.0 * k);
        // göz ve cisim kurbun içindeyken: kurbun başından sonraki, kurbun bitmesine S kalan yerler
        let inside: Vec<usize> =
            (0..q.s.len()).filter(|i| q.s[*i] >= 1500.0 - 8.0 * k && q.s[*i] + want + 5.0 <= 1500.0 + 8.0 * k).collect();
        assert!(!inside.is_empty(), "{k}");
        for i in inside {
            // 5 m'lik adım aşağı yuvarlar
            assert!(q.available[i][0] <= want && q.available[i][0] > want - 5.5, "{k}: {} ≠ {want}", q.available[i][0]);
        }
        // simetrik yolda geri gidiş ileri gidişin aynadaki halidir
        let n = q.s.len();
        assert!((0..n).all(|i| q.available[i][0] == q.available[n - 1 - i][1]));
    }
}

/// Dik yarmada kurp içi: S = R/28,65·arccos(1 − M/R) (Denklem 3-5); M, iç şerit ortasından şeve uzaklık.
#[test]
fn cut_slope_inside_the_curve_hides_the_road() {
    let t = plane(110.0);
    let r = 300.0;
    let road = Road {
        // sağa dönen uzun kurp: ileri gidişte sürücü iç şerittedir
        pis: [(0.0, 0.0, None), (1000.0, 0.0, Some(r)), (1000.0, -1000.0, None)]
            .map(|(x, y, r)| Pi { x, y, r, ls: Some(0.0), ..Default::default() })
            .to_vec(),
        pvis: [0.0, 1500.0].map(|s| Pvi { s, z: 100.0, l: None, ..Default::default() }).to_vec(),
        speed: Some(100.0),
        lanes: Some(3.5),
        shoulder: Some(1.0),
        ditch_depth: Some(0.0),
        cut_slope: Some(0.0),
        crossfall: Some(0.0),
        superelevation: false,
        widening: false,
        ..Default::default()
    };
    let (q, length) = seen(&road, &t);
    let d = Design::new(&road, |_| vec![]).unwrap();
    let c = d.alignment.curves[0];
    // sürücünün yolu eksenin 1,75 m sağında; şev 4,5 m'de; uzaklık eksen boyunca ölçülür
    for (dir, lane) in [(0, 1.75), (1, -1.75)] {
        let (r1, m) = (r - lane, 4.5 - lane);
        let want = 2.0 * r * (1.0 - m / r1).acos();
        let i = q.s.iter().position(|s| if dir == 0 { *s > c.ts + 5.0 } else { *s > c.st - 15.0 }).unwrap();
        assert!((q.available[i][dir] - want).abs() <= 5.5, "{dir}: {} ≠ {want}", q.available[i][dir]);
    }
    // gereken 170 m (Vt 100); iç şeritte 81 m görülür
    let found = issues(&q, length);
    assert_eq!(found.iter().filter(|i| i.values[1] == 170.0).count(), found.len());
    assert!(found.len() >= 2 && (found[0].values[0] - 80.0).abs() <= 5.0, "{found:?}");
    // şev yatırılınca görüş açılır; dolguda engel yoktur
    let (flat, _) = seen(&Road { cut_slope: Some(20.0), ..road.clone() }, &t);
    assert!(flat.available.iter().zip(&q.available).all(|(a, b)| a[0] >= b[0] && a[1] >= b[1]));
    let (fill, length) = seen(&road, &plane(90.0));
    assert!(issues(&fill, length).is_empty());
    assert_eq!(fill.passing, 100.0);
}
