//! Temel nesneler (şartname Bölüm 6): beklenen geometri elle ya da kapalı formülle bulunur.

mod ortak;

use ortak::*;
use pegax_edit::Editor;
use pegax_model::{Entity, Kind};
use serde_json::json;
use std::f64::consts::PI;

fn hatch_area(e: &Entity) -> f64 {
    let ring = |l: &Vec<f64>| {
        let p: Vec<&[f64]> = l.chunks(2).collect();
        (0..p.len()).map(|i| (p[i], p[(i + 1) % p.len()])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>().abs() / 2.0
    };
    let mut a: Vec<f64> = e.hatch.as_ref().unwrap().loops.iter().map(ring).collect();
    a.sort_by(|a, b| b.total_cmp(a));
    a[0] - a[1..].iter().sum::<f64>()
}

/// T6.02: çizgi ve yay, sabit ve değişen genişlik, köşe kotları.
#[test]
fn polylines() {
    let mut e = new();
    let mut p = path(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], false);
    p["widths"] = json!([[0.5, 0.5], [0.5, 0.5]]);
    let a = add(&mut e, p.clone());
    let x = e.entity(a).unwrap();
    assert_eq!((x.kind, x.width, &x.widths), (Kind::LwPolyline, 0.5, &None));
    p["widths"] = json!([[0.5, 2.0], [0.0, 1.0]]);
    let a = add(&mut e, p);
    assert_eq!(e.entity(a).unwrap().widths.unwrap(), [0.5, 2.0, 0.0, 1.0, 0.0, 0.0]);
    // yarım daire: kabarıklık 1
    let b = add(&mut e, json!({"kind": "path", "closed": false, "points": [[0, 0, 0, 0], [10, 0, 0, 1], [10, 4, 0, 0]]}));
    assert!(near(info(&mut e, b)["length"].as_f64().unwrap(), 10.0 + 2.0 * PI));
    let c = add(&mut e, json!({"kind": "path", "closed": false, "points": [[0, 0, 1, 0], [10, 0, 2, 0], [10, 4, 5, 0]]}));
    let x = e.entity(c).unwrap();
    assert_eq!((x.kind, x.f[2], x.f[6], x.f[10]), (Kind::Polyline, 1.0, 2.0, 5.0));
}

/// T6.03, T6.04: yay ve daire; teğet dairenin merkezi elle bulunur.
#[test]
fn arcs_and_circles() {
    let mut e = new();
    let a = add(&mut e, json!({"kind": "sector", "c": [5, 5], "r": 2, "start": 30, "sweep": -120}));
    let x = e.entity(a).unwrap();
    assert!(near(x.f[4], 270.0) && near(x.f[5], 30.0), "{:?}", x.f);
    assert!(near(info(&mut e, a)["length"].as_f64().unwrap(), 2.0 * PI * 2.0 / 3.0));
    let l = add(&mut e, path(&[[0.0, 0.0], [100.0, 0.0]], false));
    let m = add(&mut e, path(&[[0.0, 0.0], [0.0, 100.0]], false));
    // dört bölgeden tıklanan yerlere yakın olan
    for (p, q, c) in [([5.0, 0.0], [0.0, 5.0], [3.0, 3.0]), ([90.0, 0.0], [0.0, 1.0], [3.0, 3.0])] {
        let t = add(&mut e, json!({"kind": "tangent", "a": l, "pa": p, "b": m, "pb": q, "r": 3}));
        let f = e.entity(t).unwrap().f;
        assert!(near(f[0].abs(), c[0]) && near(f[1].abs(), c[1]) && near(f[3], 3.0), "{f:?}");
    }
    // iki daireye dıştan teğet: merkezler 10 aralıklı, yarıçaplar 2 → merkez (5, √(6² − 5²))
    let c = add(&mut e, json!({"kind": "circle", "c": [0, 50], "r": 2}));
    let d = add(&mut e, json!({"kind": "circle", "c": [10, 50], "r": 2}));
    let t = add(&mut e, json!({"kind": "tangent", "a": c, "pa": [1, 52], "b": d, "pb": [9, 52], "r": 4}));
    let f = e.entity(t).unwrap().f;
    assert!(near(f[0], 5.0) && near(f[1], 50.0 + 11f64.sqrt()), "{f:?}");
    assert!(
        run(&mut e, json!({"cmd": "add", "shapes": [{"kind": "tangent", "a": c, "pa": [1, 52], "b": d, "pb": [9, 52], "r": 1}]})).is_err()
    );
}

/// T6.06: geçiş noktalı eğri noktalarından geçer, kontrol noktalı eğrinin uçları uç noktalarıdır; elips denklemini sağlar.
#[test]
fn splines_and_ellipses() {
    let mut e = new();
    let p = [[0.0, 0.0, 0.0], [10.0, 5.0, 0.0], [20.0, -5.0, 0.0], [30.0, 0.0, 0.0]];
    let a = add(&mut e, json!({"kind": "spline", "points": p, "fit": true}));
    let s = pegax_edit::Smooth::of(&e.entity(a).unwrap()).unwrap();
    for q in p {
        assert!(s.nearest([q[0], q[1]]).1 < 1e-9);
    }
    let b = add(&mut e, json!({"kind": "spline", "points": p, "fit": false}));
    let s = pegax_edit::Smooth::of(&e.entity(b).unwrap()).unwrap();
    let [u, v] = s.domain();
    assert_eq!((s.at(u), s.at(v)), ([0.0, 0.0], [30.0, 0.0]));
    // tek parça kübik Bézier: ortası (P0 + 3P1 + 3P2 + P3) / 8
    let m = s.at((u + v) / 2.0);
    assert!(near(m[0], 15.0) && near(m[1], 0.0));
    let c = add(&mut e, json!({"kind": "spline", "points": p, "fit": true, "closed": true}));
    assert_eq!(info(&mut e, c)["single"]["closed"], json!(true));

    let l = add(&mut e, json!({"kind": "ellipse", "c": [100, 50], "axis": [8, 0], "ratio": 0.5}));
    for q in outline(&mut e, l) {
        assert!(((q[0] - 100.0) / 8.0).powi(2) + ((q[1] - 50.0) / 4.0).powi(2) - 1.0 < 1e-9);
    }
    // oran 1'den büyük verilirse büyük eksen öteki olur
    let m = add(&mut e, json!({"kind": "ellipse", "c": [0, 0], "axis": [4, 0], "ratio": 2, "from": 0, "to": 90}));
    let s = pegax_edit::Smooth::of(&e.entity(m).unwrap()).unwrap();
    let [u, v] = s.domain();
    let (p, q) = (s.at(u), s.at(v));
    assert!(near(p[0], 4.0) && near(p[1], 0.0) && near(q[0], 0.0) && near(q[1], 8.0), "{p:?} {q:?}");
    // 45° doğrultusunda biten yay gerçekten o doğrultudadır
    let m = add(&mut e, json!({"kind": "ellipse", "c": [0, 0], "axis": [8, 0], "ratio": 0.5, "from": 0, "to": 45}));
    let s = pegax_edit::Smooth::of(&e.entity(m).unwrap()).unwrap();
    let q = s.at(s.domain()[1]);
    assert!(near(q[0], q[1]) && q[0] > 0.0, "{q:?}");
}

/// T6.07, T6.08: tarama, sınırı ve adalarıyla; sınır değişince aynı adımda yenilenir, geri alınca eskisi gelir.
#[test]
fn a_hatch_follows_its_boundary() {
    let mut e = new();
    let sq = add(&mut e, path(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], true));
    let hole = add(&mut e, path(&[[4.0, 4.0], [6.0, 4.0], [6.0, 6.0], [4.0, 6.0]], true));
    let style = json!({"name": "ANSI31", "angle": 15, "scale": 0.5, "origin": [1, 2], "transparency": 30});
    let h = run(&mut e, json!({"cmd": "hatch", "at": [1, 1], "style": style, "layer": "T", "color": 3})).unwrap()[0];
    let x = e.entity(h).unwrap();
    assert_eq!((x.layer.as_deref(), x.color), (Some("T"), 3));
    assert!(near(hatch_area(&x), 96.0));
    let single = info(&mut e, h)["single"].clone();
    assert_eq!(
        (&single["fill"], &single["bound"]),
        (&json!({"name": "ANSI31", "angle": 15.0, "scale": 0.5, "origin": [1.0, 2.0], "transparency": 30.0}), &json!(true))
    );
    let of = |e: &Editor| {
        let f = e.fills();
        assert_eq!(f.len(), 1);
        let id = *f.keys().next().unwrap();
        assert_eq!(e.refilled(id).unwrap().hatch, e.entity(id).unwrap().hatch);
        hatch_area(&e.entity(id).unwrap())
    };
    let r = call(&mut e, json!({"cmd": "preview", "request": {"cmd": "vertex", "id": sq, "index": 2, "to": [20, 10, 0]}})).unwrap();
    assert_eq!(r["fills"], json!(1));
    run(&mut e, json!({"cmd": "vertex", "id": sq, "index": 2, "to": [20, 10, 0]})).unwrap();
    assert!(near(of(&e), 146.0));
    run(&mut e, json!({"cmd": "move", "ids": [hole], "d": [1, 0], "copy": false})).unwrap();
    assert!(near(of(&e), 146.0));
    assert!(e.undo() && e.undo());
    assert!(near(of(&e), 96.0));
    assert!(e.redo() && e.redo());
    assert!(near(of(&e), 146.0));
    // sınırı silinen tarama kalır, bağı kopar
    let hole = living(&mut e).into_iter().find(|i| e.entity(*i).is_ok_and(|x| x.kind == Kind::LwPolyline && x.f[1] == 5.0)).unwrap();
    let r = call(&mut e, json!({"cmd": "delete", "ids": [hole]})).unwrap();
    assert_eq!((r["broken"].as_u64(), e.fills().len()), (Some(1), 0));
}

/// T6.07: çizgi ağından (tek tek kapalı olmayan sınır), nesneden ve harita deseniyle; hepsi birden taşınınca bağ kalır.
#[test]
fn hatches_from_lines_and_objects() {
    let mut e = new();
    let l: Vec<u32> = [[[-1.0, 0.0], [20.0, 0.0]], [[10.0, -1.0], [10.0, 11.0]], [[20.0, 10.0], [-1.0, 10.0]], [[0.0, 11.0], [0.0, -1.0]]]
        .iter()
        .map(|p| add(&mut e, path(p, false)))
        .collect();
    let h = run(&mut e, json!({"cmd": "hatch", "at": [5, 5], "style": {"name": "ORMAN"}})).unwrap()[0];
    assert!(near(hatch_area(&e.entity(h).unwrap()), 100.0));
    run(&mut e, json!({"cmd": "move", "ids": [l[1]], "d": [5, 0], "copy": false})).unwrap();
    let f = e.fills();
    assert!(f.len() == 1 && near(hatch_area(&e.entity(*f.keys().next().unwrap()).unwrap()), 150.0));
    let mut all: Vec<u32> = f.values().next().unwrap().sources.clone();
    all.extend(f.keys());
    run(&mut e, json!({"cmd": "move", "ids": all, "d": [1000, 0], "copy": false})).unwrap();
    let id = *e.fills().keys().next().unwrap();
    let x = e.entity(id).unwrap();
    assert!(near(hatch_area(&x), 150.0) && x.hatch.unwrap().loops[0][0] >= 1000.0);
    // kopyanın bağı kopyayadır
    let mut all = e.fills()[&id].sources.clone();
    all.push(id);
    run(&mut e, json!({"cmd": "move", "ids": all, "d": [0, 500], "copy": true})).unwrap();
    assert_eq!(e.fills().len(), 2);
    let c = add(&mut e, json!({"kind": "ellipse", "c": [0, 500], "axis": [10, 0], "ratio": 0.5}));
    let h = run(&mut e, json!({"cmd": "hatch", "ids": [c], "style": {"name": "SOLID"}})).unwrap()[0];
    assert!((hatch_area(&e.entity(h).unwrap()) / (50.0 * PI) - 1.0).abs() < 1e-3);
    // görünümü değişen tarama bağlı kalır
    run(&mut e, json!({"cmd": "hatchEdit", "ids": [h], "style": {"name": "SU", "scale": 2}})).unwrap();
    assert_eq!(e.fills().len(), 3);
    assert!(run(&mut e, json!({"cmd": "hatch", "ids": [c], "style": {"name": "YOK"}})).is_err());
}

/// T6.09: açık sınırda tarama yapılmaz, boşluğun iki ucu söylenir.
#[test]
fn an_open_boundary_shows_its_gap() {
    let mut e = new();
    add(&mut e, path(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0], [0.0, 0.5]], false));
    let r = call(&mut e, json!({"cmd": "hatch", "at": [5, 5], "style": {}})).unwrap();
    let pairs: Vec<[P2; 2]> = serde_json::from_value(r["gaps"].clone()).unwrap();
    let mut gaps = pairs.concat();
    gaps.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert_eq!(gaps, [[0.0, 0.0], [0.0, 0.5]]);
    assert!(e.fills().is_empty());
}

/// T6.10: bulutun yayları dışarı bakar, halkasını içerir; köşesi tutamakla taşınır, nesneden de yapılır.
#[test]
fn clouds() {
    let mut e = new();
    let ring = [[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [0.0, 20.0]];
    for flip in [false, true] {
        let mut r = ring;
        if flip {
            r.reverse();
        }
        let c = add(&mut e, json!({"kind": "cloud", "ring": r, "size": 4}));
        let x = e.entity(c).unwrap();
        // çevre 120, yay boyu 4
        assert_eq!((x.f.len() - 1) / 3, 30);
        // kabarıklık 0,5: kiriş 4 olan dilimin alanı r²(θ − sin θ)/2, r = 2,5, θ = 4 atan 0,5
        let t = 4.0 * 0.5f64.atan();
        let area = 800.0 + 30.0 * 6.25 * (t - t.sin()) / 2.0;
        assert!(near(info(&mut e, c)["area"].as_f64().unwrap(), area));
        let g = call(&mut e, json!({"cmd": "grips", "ids": [c], "limit": 100})).unwrap();
        assert_eq!(g.as_array().unwrap().len(), 4);
        let k = g.as_array().unwrap().iter().find(|g| g["p"][0] == 40.0 && g["p"][1] == 20.0).unwrap()["index"].clone();
        let d = run(&mut e, json!({"cmd": "grip", "items": [{"id": c, "kind": "vertex", "index": k}], "to": [60, 20]})).unwrap()[0];
        assert!(outline(&mut e, d).iter().any(|p| p[0] > 59.0));
        let g = call(&mut e, json!({"cmd": "grips", "ids": [d], "limit": 100})).unwrap();
        assert!(g.as_array().unwrap().iter().any(|g| g["p"][0] == 60.0));
        assert!(near(info(&mut e, d)["single"]["cloud"].as_f64().unwrap(), 4.0));
    }
    let c = add(&mut e, json!({"kind": "circle", "c": [200, 0], "r": 10}));
    let d = run(&mut e, json!({"cmd": "cloudOf", "ids": [c], "size": 3, "keep": true})).unwrap()[0];
    let far = outline(&mut e, d).iter().map(|p| (p[0] - 200.0).hypot(p[1])).fold((f64::MAX, 0f64), |m, r| (m.0.min(r), m.1.max(r)));
    assert!(far.0 > 9.8 && far.1 > 10.5 && far.1 < 11.0, "{far:?}");
}

/// T6.11: yardımcı çizgi sınırları büyütmez, dönüşüme uyar, budanan nesneye sınır olur.
#[test]
fn construction_lines() {
    let mut e = new();
    let l = add(&mut e, path(&[[0.0, 0.0], [10.0, 0.0]], false));
    let x = add(&mut e, json!({"kind": "ray", "p": [4, 0, 0], "d": [0, 5], "both": true}));
    let r = add(&mut e, json!({"kind": "ray", "p": [0, 3, 0], "d": [3, 4], "both": false}));
    let f = e.entity(r).unwrap().f;
    assert!(near(f[3], 0.6) && near(f[4], 0.8));
    let r = run(&mut e, json!({"cmd": "rotate", "ids": [r], "c": [0, 3], "deg": 90, "copy": false})).unwrap()[0];
    let f = e.entity(r).unwrap().f;
    assert!(near(f[3], -0.8) && near(f[4], 0.6));
    let t = run(&mut e, json!({"cmd": "trim", "id": l, "x": 8, "y": 0, "visible": []})).unwrap()[0];
    assert!(near(e.entity(t).unwrap().f[3], 4.0));
    assert!(call(&mut e, json!({"cmd": "info", "ids": [x]})).unwrap()["count"] == json!(1));
}

/// T6.12: alan, Gauss formülünün tam sayılarla bağımsız hesabına eşit (gerçek ölçekte, büyük koordinatta).
#[test]
fn parcel_areas() {
    let mut e = new();
    let mut seed = 7u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    for _ in 0..50 {
        let n = 3 + next(12) as usize;
        // yıldız biçimli çokgen, mm cinsinden tam sayı
        let v: Vec<[i128; 2]> = (0..n)
            .map(|k| {
                let (a, r) = (2.0 * PI * k as f64 / n as f64, 20_000.0 + next(60_000) as f64);
                [500_000_000 + (r * a.cos()) as i128, 4_400_000_000 + (r * a.sin()) as i128]
            })
            .collect();
        let twice: i128 = (0..n).map(|i| (v[i], v[(i + 1) % n])).map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum();
        let want = twice.abs() as f64 / 2.0 / 1e6;
        let p: Vec<P2> = v.iter().map(|p| [p[0] as f64 / 1e3, p[1] as f64 / 1e3]).collect();
        let id = add(&mut e, path(&p, true));
        let got = info(&mut e, id)["area"].as_f64().unwrap();
        assert!((got - want).abs() < 1e-5, "{got} {want}");
    }
}

/// T6.13: ortak köşe taşınınca komşular birlikte gider; T birleşiminde de boşluk ve bindirme olmaz.
#[test]
fn neighbours_share_their_corners() {
    let mut e = new();
    let total = |e: &mut Editor| -> f64 { living(e).into_iter().map(|i| info(e, i)["area"].as_f64().unwrap()).sum() };
    let a = add(&mut e, path(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], true));
    add(&mut e, path(&[[10.0, 0.0], [20.0, 0.0], [20.0, 10.0], [10.0, 10.0]], true));
    let up = add(&mut e, path(&[[0.0, 10.0], [20.0, 10.0], [20.0, 20.0], [0.0, 20.0]], true));
    // A ile B'nin (10, 10) köşesi üstteki parselin kenarı üzerindedir
    let made = run(&mut e, json!({"cmd": "vertex", "id": a, "index": 2, "to": [12, 13, 0], "shared": true})).unwrap();
    assert_eq!(made.len(), 3);
    assert!(near(total(&mut e), 400.0));
    assert!(e.undo());
    // üstteki parselin (0, 10) köşesi oynarsa kenarındaki (10, 10) köşesi yerinde kalır
    let made = run(&mut e, json!({"cmd": "vertex", "id": up, "index": 0, "to": [-3, 12, 0], "shared": true})).unwrap();
    assert_eq!(made.len(), 2);
    let alone = run(&mut e, json!({"cmd": "vertex", "id": made[0], "index": 0, "to": [1, 1, 0]})).unwrap();
    assert_eq!(alone.len(), 1);
    assert!(e.undo());
    // dış sınır (0,0)–(20,0)–(20,20)–(0,20)–(−3,12): üst parselin sol kenarı da kaydı, toplam bu çokgenin alanıdır
    assert!(near(total(&mut e), 400.0 + 3.0 * 20.0 / 2.0), "{}", total(&mut e));
}

/// Özellikler'deki geçerli çizgi tipi ve kalınlık yeni nesneye yazılır; “Katmandan” ise nesnede değer durmaz.
#[test]
fn current_linetype_and_weight() {
    let mut e = new();
    let line = path(&[[0.0, 0.0], [10.0, 0.0]], false);
    let made = |e: &mut Editor, more: serde_json::Value| {
        let mut v = json!({"cmd": "add", "shapes": [line.clone()], "layer": "A"});
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        run(e, v).map(|l| e.entity(l[0]).unwrap())
    };
    let x = made(&mut e, json!({"linetype": "DASHED", "lineweight": 50})).unwrap();
    assert_eq!((x.linetype.as_deref(), x.lineweight), (Some("DASHED"), Some(50)));
    let x = made(&mut e, json!({"linetype": "ByLayer", "lineweight": -1})).unwrap();
    assert_eq!((x.linetype, x.lineweight), (None, None));
    for bad in [json!({"linetype": "YOK"}), json!({"lineweight": 7})] {
        assert!(made(&mut e, bad).is_err());
    }
}
