//! `tasarim/v3/referans/yol`: üç kırmızı çizginin kübajı ve kural bulguları, şev kurallarının sonucu.

use pegax_calc::check::{self, Issue};
use pegax_calc::earthwork::{cross_section, table, End};
use pegax_calc::road::{Design, Road};
use pegax_calc::sight;
use pegax_calc::slope::{Limit, SlopeRule, Stratum};
use pegax_tin::{surface, Tin};
use serde_json::Value;

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tasarim/v3/referans/yol/");
fn read(name: &str) -> String {
    std::fs::read_to_string(format!("{DIR}{name}")).unwrap()
}
fn ground() -> Tin {
    let line = |l: &str| {
        let v: Vec<f64> = l.split_whitespace().map(|v| v.parse().unwrap()).collect();
        [v[0], v[1], v[2]]
    };
    let p: Vec<[f64; 3]> = read("zemin.txt").lines().map(line).collect();
    Tin::new(surface::build(&p, &[], None, 60.0, "Zemin").surface.unwrap().to_tin().unwrap())
}
fn design(r: &Road, t: &Tin) -> Design {
    Design::new(r, |a| {
        let n = (a.length / 5.0) as usize;
        let at = |i| {
            let s = a.length * i as f64 / n as f64;
            let p = a.at(s).p;
            [s, t.z_at(p[0], p[1])]
        };
        (0..=n).map(at).collect()
    })
    .unwrap()
}
fn issues(d: &Design, t: &Tin) -> Vec<Issue> {
    let b = sight::Built::new(d, t);
    let mut out = check::check(d);
    out.extend(sight::issues(&sight::sight(&b, &b.driver()), d.alignment.length));
    check::sort(&mut out);
    out
}
fn near(a: f64, b: f64, by: f64, what: &str) {
    assert!((a - b).abs() <= by, "{what}: {a} beklenen {b}");
}

#[test]
fn three_grade_lines() {
    let t = ground();
    let want: Value = serde_json::from_str(&read("beklenen.json")).unwrap();
    for name in ["eski", "yeni", "duzeltilmis"] {
        let r: Road = serde_json::from_str(&read(&format!("{name}.json"))).unwrap();
        let (d, w) = (design(&r, &t), &want[name]);
        let q = table(&d, &t);
        let n = |k: &str| w[k].as_f64().unwrap();
        near(d.alignment.length, n("boy"), 0.001, name);
        near(q.cut, n("kazi"), 0.1, name);
        near(q.fill, n("dolgu"), 0.1, name);
        near(q.rows.last().unwrap().mass, n("kazi_fazlasi"), 0.1, name);
        let have = issues(&d, &t);
        let list = w["bulgular"].as_array().unwrap();
        assert_eq!(have.len(), list.len(), "{name}: {have:?}");
        for (h, w) in have.iter().zip(list) {
            let h = serde_json::to_value(h).unwrap();
            assert_eq!((&h["rule"], &h["severity"]), (&w["kural"], &w["onem"]), "{name}");
            for (a, b) in [("s0", "s0"), ("s1", "s1")] {
                near(h[a].as_f64().unwrap(), w[b].as_f64().unwrap(), 1e-6, name);
            }
            for (a, b) in h["values"].as_array().unwrap().iter().zip(w["degerler"].as_array().unwrap()) {
                near(a.as_f64().unwrap(), b.as_f64().unwrap(), 1e-6, name);
            }
        }
        // eski iki değer, açık yazılmış iki kuralla aynıdır
        let rules = r.rules(&d.used);
        let same = table(&design(&Road { slope_rules: rules, ..r }, &t), &t);
        assert_eq!((same.cut.to_bits(), same.fill.to_bits()), (q.cut.to_bits(), q.fill.to_bits()));
    }
}

fn rules() -> Vec<SlopeRule> {
    let r = |name: &str, cut, layer, height, slope, step| SlopeRule {
        name: name.into(),
        cut,
        layer,
        height,
        slope,
        step,
        ..Default::default()
    };
    vec![
        r("Kaya", true, Some(1), [None, None], 1.0 / 3.0, 2.0),
        r("Toprak", true, Some(0), [None, None], 1.0, 0.0),
        r("Alçak dolgu", false, None, [None, Some(3.0)], 2.0, 0.0),
        r("Yüksek dolgu", false, None, [Some(3.0), None], 1.5, 0.0),
    ]
}

#[test]
fn slope_rules_with_rock_and_wall() {
    let t = ground();
    let r: Road = serde_json::from_str(&read("duzeltilmis.json")).unwrap();
    let r = Road {
        strata: vec![Stratum { name: "Kaya".into(), depth: 3.0, surface: None }],
        slope_rules: rules(),
        limits: vec![Limit { s0: 560.0, s1: 700.0, side: 1, distance: 12.0 }],
        ..r
    };
    let d = design(&r, &t);
    let q = table(&d, &t);
    near(q.cut, 38338.8, 0.002 * 38338.8, "kazı");
    near(q.fill, 14104.9, 0.002 * 14104.9, "dolgu");
    // tabakalar kazıyı tam böler
    near(q.classes.iter().sum(), q.cut, 1e-6 * q.cut, "tabakalar");
    assert!(q.classes[1] > 1000.0);
    let c = cross_section(&d, &t, 640.0);
    assert_eq!((c.walls, c.ends), ([0.0, 4.5], [End::Cut; 2]));
    near(c.area.cut, 156.72, 0.002 * 156.72, "0+640");
    assert!(c.design.last().unwrap()[0] <= 12.0 + 1e-9);
    // hiçbir kesitte sağ yan sınırı aşmaz
    assert!(q.rows.iter().filter(|r| r.s >= 560.0 && r.s <= 700.0).all(|r| r.toes[1] <= 12.0 + 1e-9));
    // kaya aynı derinlikte ayrı yüzeyken sonuç aynıdır
    let mut low = t.m.clone();
    low.z.iter_mut().for_each(|z| *z -= 3.0);
    let mut e = design(&r, &t);
    e.set_stratum(0, std::sync::Arc::new(Tin::new(low)));
    let p = table(&e, &t);
    near(p.cut, q.cut, 1e-3, "yüzeyli kaya");
}

/// `tasarim/v3/referans/kazi`: terasman, altı temel, geri dolgu; F'nin parsel aşımı ve iksalı kenarı.
#[test]
fn staged_excavation() {
    use pegax_calc::dig::{solve, Area, Dig, Earth, EdgeSlope, Kind, Stage};
    use pegax_calc::pit;
    let file = |n: &str| std::fs::read_to_string(format!("{DIR}../kazi/{n}")).unwrap();
    let line = |l: &str| {
        let v: Vec<f64> = l.split_whitespace().map(|v| v.parse().unwrap()).collect();
        [v[0], v[1], v[2]]
    };
    let p: Vec<[f64; 3]> = file("zemin.txt").lines().map(line).collect();
    let t = Tin::new(surface::build(&p, &[], None, 0.0, "Z").surface.unwrap().to_tin().unwrap());
    let (input, want): (Value, Value) =
        (serde_json::from_str(&file("girdi.json")).unwrap(), serde_json::from_str(&file("beklenen.json")).unwrap());
    let ring = |v: &Value| -> Vec<[f64; 2]> { serde_json::from_value(v.clone()).unwrap() };
    let n = |k: &str| want[k].as_f64().unwrap();
    let pads = input["platformlar"].as_object().unwrap().iter().map(|(name, v)| Area {
        name: name.clone(),
        kind: Kind::Platform,
        ring: ring(&v["cizgi"]),
        level: v["kot"].as_f64(),
        ..Default::default()
    });
    let pits: Vec<Area> = input["temeller"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, v)| Area {
            name: name.clone(),
            ring: ring(&v["cizgi"]),
            level: v["taban_kotu"].as_f64(),
            gap: 0.5,
            slope: 0.5,
            ..Default::default()
        })
        .collect();
    let ground = |p: [f64; 2]| t.z_at(p[0], p[1]);
    let parcel = ring(&input["parsel"]);
    let stages = vec![
        Stage { areas: pads.collect(), ..Default::default() },
        Stage { areas: pits.clone(), ..Default::default() },
        Stage { backfill: true, ..Default::default() },
    ];
    let run = |s: &[Stage]| -> Dig {
        solve(&Earth { ground: &ground, tops: vec![] }, s, &[], Some(&parcel), &[], None).map_err(|e| format!("{e:?}")).unwrap()
    };
    let d = run(&stages);
    let close = |a: f64, k: &str| near(a, n(k), 0.002 * n(k), k);
    close(d.stages[0].cut, "terasman_kazi");
    close(d.stages[0].fill, "terasman_dolgu");
    close(d.stages[1].cut, "temel_birlesik");
    close(d.stages[2].fill, "geri_dolgu");
    close(d.stages[2].structure, "yapi_hacmi");
    near(d.stages[1].common, n("ortak_yer"), 1.0, "ortak yer");
    for (a, p) in pits.iter().zip(&d.stages[1].parts) {
        let w = want["temel_tek_tek"][&a.name].as_f64().unwrap();
        near(p.cut, w, 0.002 * w, &a.name);
    }
    // yalnız F'nin doğu şevi parseli aşar; öneri o kenarı iksalı dik yapmaktır
    let over: Vec<_> = d.stages[1].parts.iter().enumerate().flat_map(|(i, p)| p.over.iter().map(move |o| (i, *o))).collect();
    assert_eq!(over.len(), 1);
    // beklenen 0,52, 0,2 m'lik ağın hücre ortalarında okunmuştur: aynı ağda aynı sayı çıkar, kesin çizgi en çok yarım köşegen ötededir
    let mut cells = 0.0f64;
    for i in 0..840 * 550 {
        let p = [-8.0 + 0.2 * (i % 840) as f64 + 0.1, -8.0 + 0.2 * (i / 840) as f64 + 0.1];
        if p[0] < 144.0 || pegax_calc::raster::inside(&parcel, p) {
            continue;
        }
        let z = d.at(ground, p);
        if z[1] - z[2] > 0.0 {
            cells = cells.max(pegax_calc::raster::away(&parcel, p));
        }
    }
    near(cells, n("F_parsel_tasmasi_m"), 0.005, "taşma, ağda");
    assert!((0.0..0.1415).contains(&(over[0].1.distance - cells)), "{}", over[0].1.distance);
    let mut s = stages.clone();
    s[1].areas[over[0].0].edges = vec![EdgeSlope { edge: over[0].1.from.unwrap(), shored: true, ..Default::default() }];
    let e = run(&s);
    close(e.stages[1].cut, "F_dogu_kenari_iksali_temel");
    let left: Vec<_> = e.stages[1].parts.iter().map(|p| (p.shored.len(), p.over.clone())).collect();
    assert!(left.iter().all(|p| p.1.is_empty()) && left[5].0 == 1, "{left:?} {:?}", over[0]);
    // doğal zeminden tek tek: bugünkü motor aynı kalır, yeni hesap onunla uyuşur
    for (i, a) in pits.iter().enumerate() {
        let w = want["dogal_zeminden_tek_tek"]["motor"][i].as_f64().unwrap();
        let one = pit::Input {
            foundation: &a.ring,
            bottom: a.level.unwrap(),
            gap: 0.5,
            slope: pit::Slope { slope: 0.5, berm: None },
            soils: &[],
            parcel: None,
        };
        near(pit::solve(|x, y| t.z_at(x, y), &one).unwrap().volume, w, 0.01, &a.name);
        let alone = run(&[Stage { areas: vec![a.clone()], ..Default::default() }]);
        near(alone.stages[0].cut, w, 0.002 * w, &a.name);
    }
}

/// 0+270–0+360 dere kurbunun hatası düşey kurp bandındadır; öneri 100 m'dir ve uygulanınca hata kalkar.
#[test]
fn the_sag_curve_is_repaired_as_proposed() {
    use pegax_calc::bands::{bands, Band, Fix};
    use pegax_calc::check::{Rule, Severity};
    let t = ground();
    let mut r: Road = serde_json::from_str(&read("yeni.json")).unwrap();
    let d = design(&r, &t);
    let all = bands(&d, &issues(&d, &t));
    let of = |b: Band| all.iter().find(|x| x.0 == b).unwrap().1.clone();
    let bad: Vec<_> = of(Band::Vertical).into_iter().filter(|c| c.severity == Some(Severity::Error)).collect();
    assert_eq!(bad.len(), 1);
    near(bad[0].s0, 270.0, 1e-6, "başı");
    near(bad[0].s1, 360.0, 1e-6, "sonu");
    near(bad[0].value.unwrap(), 14.03, 0.005, "K");
    let Some(Fix::Length { pvi, l }) = bad[0].fix else { panic!("{bad:?}") };
    assert_eq!(l, 100.0);
    // her bulgu tek bandda, bir kez
    let count: usize = all.iter().flat_map(|b| &b.1).map(|c| c.issues.len()).sum();
    assert_eq!(count, issues(&d, &t).len());
    let s = d.profile.pvis[pvi].s + d.start;
    let p = r.pvis.iter_mut().find(|p| (p.s - s).abs() < 1e-6).unwrap();
    p.l = Some(l);
    let d = design(&r, &t);
    assert!(issues(&d, &t).iter().all(|i| i.rule != Rule::SagSharp));
}
