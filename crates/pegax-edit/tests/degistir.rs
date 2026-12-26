//! Değiştirme komutları (şartname Bölüm 7). Her `run`, önizlemenin onay sonrası geometriyle bire bir aynı olduğunu da denetler
//! (T7.26). Beklenen değerler elle ya da kapalı formülledir.

mod ortak;

use ortak::*;
use pegax_edit::{Editor, Fault, Smooth, Track};
use pegax_model::Kind;
use serde_json::json;
use std::f64::consts::PI;
use std::time::Instant;

fn line(e: &mut Editor, a: P2, b: P2) -> u32 {
    add(e, path(&[a, b], false))
}
fn square(e: &mut Editor, x: f64, y: f64, w: f64) -> u32 {
    add(e, path(&[[x, y], [x + w, y], [x + w, y + w], [x, y + w]], true))
}
fn f(e: &Editor, id: u32) -> Vec<f64> {
    e.entity(id).unwrap().f
}
fn close(a: &[f64], b: &[f64]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(*a, *b)), "{a:?}\n{b:?}");
}
fn measure(e: &mut Editor, id: u32, what: &str) -> f64 {
    info(e, id)[what].as_f64().unwrap()
}

/// T7.01, T7.18: kilitli nesne silinmez, taşınmaz; kopyası kilitsizdir; kilit açılınca silinir.
#[test]
fn object_lock() {
    let mut e = new();
    let (a, b) = (line(&mut e, [0.0, 0.0], [10.0, 0.0]), line(&mut e, [0.0, 5.0], [10.0, 5.0]));
    let a = run(&mut e, json!({"cmd": "lock", "ids": [a], "on": true})).unwrap()[0];
    assert!(matches!(run(&mut e, json!({"cmd": "delete", "ids": [a]})), Err(Fault::Locked)));
    assert!(run(&mut e, json!({"cmd": "move", "ids": [a], "d": [1, 1], "copy": false})).is_err());
    assert!(run(&mut e, json!({"cmd": "grip", "items": [{"id": a, "kind": "vertex", "index": 0}], "to": [1, 1]})).is_err());
    // karışık seçimde yalnız kilitsiz değişir
    let r = call(&mut e, json!({"cmd": "delete", "ids": [a, b]})).unwrap();
    assert_eq!((r["skipped"].as_u64(), living(&mut e)), (Some(1), vec![a]));
    let c = run(&mut e, json!({"cmd": "move", "ids": [a], "d": [0, 9], "copy": true})).unwrap()[0];
    assert_eq!(e.entity(c).unwrap().flags & 16, 0);
    let a = run(&mut e, json!({"cmd": "lock", "ids": [a], "on": false})).unwrap()[0];
    run(&mut e, json!({"cmd": "delete", "ids": [a, c]})).unwrap();
    assert!(living(&mut e).is_empty());
}

/// T7.03, T7.04: paralel taşıma ve kopyalama, noktadan geçen ve çoklu öteleme, katman.
#[test]
fn offsets() {
    let mut e = new();
    let a = line(&mut e, [0.0, 0.0], [10.0, 0.0]);
    let m = run(&mut e, json!({"cmd": "offset", "id": a, "distance": 2, "side": [5, 1], "count": 3})).unwrap();
    assert_eq!(m.iter().map(|i| f(&e, *i)[1]).collect::<Vec<_>>(), [2.0, 4.0, 6.0]);
    let m = run(&mut e, json!({"cmd": "offset", "id": a, "distance": 0, "side": [0, 0], "through": [3, -7.5], "layer": "YENI"})).unwrap();
    assert_eq!((f(&e, m[0])[1], e.entity(m[0]).unwrap().layer.as_deref()), (-7.5, Some("YENI")));
    let m = run(&mut e, json!({"cmd": "offset", "id": a, "distance": 1, "side": [5, -1], "replace": true})).unwrap();
    assert!(near(f(&e, m[0])[1], -1.0) && e.entity(a).is_err() || !living(&mut e).contains(&a));
}

/// T7.05: ötelenen yay, elips ve eğrinin her noktası kaynaktan tam öteleme kadar uzaktadır (≤ 1e-6 m).
#[test]
fn offset_distance_is_exact() {
    let mut e = new();
    let shapes = [
        json!({"kind": "sector", "c": [0, 0], "r": 50, "start": 10, "sweep": 200}),
        json!({"kind": "ellipse", "c": [0, 0], "axis": [80, 30], "ratio": 0.4}),
        json!({"kind": "ellipse", "c": [0, 0], "axis": [80, 0], "ratio": 0.6, "from": 20, "to": 200}),
        json!({"kind": "spline", "fit": true, "points": [[0, 0, 0], [40, 30, 0], [90, -20, 0], [150, 10, 0], [200, 90, 0]]}),
        json!({"kind": "spline", "fit": false, "points": [[500_000, 4_400_000, 0], [500_040, 4_400_060, 0], [500_090, 4_399_980, 0], [500_150, 4_400_010, 0], [500_200, 4_400_090, 0]]}),
        json!({"kind": "spline", "fit": true, "closed": true, "points": [[0, 0, 0], [100, 0, 0], [100, 80, 0], [0, 80, 0]]}),
    ];
    for s in shapes {
        let a = add(&mut e, s);
        let from = e.entity(a).unwrap();
        for side in [[1e6, 1e7], [30.0, 1.0]] {
            let id = run(&mut e, json!({"cmd": "offset", "id": a, "distance": 5, "side": side})).unwrap()[0];
            let made = e.entity(id).unwrap();
            let far = |p: P2| match (Smooth::of(&from), Track::of(&from)) {
                (Some(s), _) => s.nearest(p).1,
                (_, Some(t)) => t.nearest(p).1,
                _ => f64::NAN,
            };
            let points: Vec<P2> = match Smooth::of(&made) {
                Some(s) => {
                    let [a, b] = s.domain();
                    (0..=4000).map(|k| s.at(a + (b - a) * k as f64 / 4000.0)).collect()
                }
                None => outline(&mut e, id),
            };
            let worst = points.into_iter().map(|p| (far(p) - 5.0).abs()).fold(0.0, f64::max);
            assert!(worst <= 1e-6, "{:?} {worst}", from.kind);
        }
    }
    // eğrilik yarıçapından büyük öteleme sığmaz
    let a = add(&mut e, json!({"kind": "ellipse", "c": [0, 0], "axis": [10, 0], "ratio": 0.2}));
    assert!(run(&mut e, json!({"cmd": "offset", "id": a, "distance": 1, "side": [0, 0]})).is_err());
}

/// T7.06: çekilen çizgi değdiği nesneleri budar ya da uzatır; tek adımdır.
#[test]
fn trim_and_extend_by_a_line() {
    let mut e = new();
    line(&mut e, [10.0, -100.0], [10.0, 100.0]);
    line(&mut e, [20.0, -100.0], [20.0, 100.0]);
    let bars: Vec<u32> = (0..5).map(|k| line(&mut e, [0.0, k as f64 * 5.0], [30.0, k as f64 * 5.0])).collect();
    let s = add(&mut e, json!({"kind": "spline", "fit": true, "points": [[0, 40, 0], [15, 45, 0], [30, 40, 0]]}));
    let m = run(&mut e, json!({"cmd": "trimLine", "path": [[15, -1], [15, 50]], "extend": false, "visible": []})).unwrap();
    assert_eq!(m.len(), 12);
    let l: f64 =
        m.iter().filter(|i| e.entity(**i).unwrap().kind == Kind::Line).map(|i| Track::of(&e.entity(*i).unwrap()).unwrap().length()).sum();
    assert!(near(l, 100.0));
    for i in m.iter().filter(|i| e.entity(**i).unwrap().kind == Kind::Spline) {
        let c = Smooth::of(&e.entity(*i).unwrap()).unwrap();
        let d = c.domain().map(|u| c.at(u)[0]);
        assert!([d[0], d[1]].iter().any(|x| (x - 10.0).abs() < 1e-7 || (x - 20.0).abs() < 1e-7), "{d:?}");
    }
    assert!(e.undo());
    assert!(bars.iter().all(|b| living(&mut e).contains(b)) && living(&mut e).contains(&s));
    // yalnız değdikleri ve sınırı olanlar
    let short = line(&mut e, [0.0, 60.0], [5.0, 60.0]);
    let m = run(&mut e, json!({"cmd": "trimLine", "path": [[4, 59], [4, 61]], "extend": true, "visible": []})).unwrap();
    assert!(m.len() == 1 && !living(&mut e).contains(&short));
    close(&f(&e, m[0]), &[0.0, 60.0, 0.0, 10.0, 60.0, 0.0]);
}

/// T7.27: 10 000 nesne tek çizgiyle, 200 ms içinde budanır (arayüz payı ayrı ölçülür) ve tek adımda geri alınır.
#[test]
fn ten_thousand_at_once() {
    let mut e = new();
    let shapes: Vec<_> = (0..10_000)
        .map(|k| path(&[[0.0, k as f64], [30.0, k as f64]], false))
        .chain([path(&[[10.0, -1.0], [10.0, 1e4]], false), path(&[[20.0, -1.0], [20.0, 1e4]], false)])
        .collect();
    call(&mut e, json!({"cmd": "add", "shapes": shapes})).unwrap();
    call(&mut e, json!({"cmd": "pick", "x": 0, "y": 0, "max": 1, "visible": []})).unwrap();
    let mut best = f64::MAX;
    for _ in 0..3 {
        let t = Instant::now();
        call(&mut e, json!({"cmd": "trimLine", "path": [[15, -0.5], [15, 9999.5]], "extend": false, "visible": []})).unwrap();
        best = best.min(t.elapsed().as_secs_f64() * 1e3);
        assert_eq!(living(&mut e).len(), 20_002);
        assert!(e.undo());
        assert_eq!(living(&mut e).len(), 10_002);
    }
    println!("10 000 nesne: {best:.0} ms");
    assert!(best < 200.0, "{best}");
}

/// T7.07, T7.14: köşe, yuvarlatma ve pah; yay ve çoklu çizgi parçasıyla da.
#[test]
fn corners() {
    let mut e = new();
    let two = |e: &mut Editor| (line(e, [2.0, 0.0], [10.0, 0.0]), line(e, [0.0, -3.0], [0.0, 10.0]));
    let cmd = |a, b, more: serde_json::Value| {
        let mut r = json!({"cmd": "fillet", "a": a, "pa": [8, 0], "b": b, "pb": [0, 8], "r": 0});
        r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        r
    };
    // 0: uzayan uzar, taşan kesilir
    let (a, b) = two(&mut e);
    let m = run(&mut e, cmd(a, b, json!({}))).unwrap();
    close(&f(&e, m[0]), &[0.0, 0.0, 0.0, 10.0, 0.0, 0.0]);
    close(&f(&e, m[1]), &[0.0, 0.0, 0.0, 0.0, 10.0, 0.0]);
    let (a, b) = two(&mut e);
    let m = run(&mut e, cmd(a, b, json!({"chamfer": [3, 4]}))).unwrap();
    close(&f(&e, m[2]), &[3.0, 0.0, 0.0, 0.0, 4.0, 0.0]);
    assert!(near(f(&e, m[0])[0], 3.0) && near(f(&e, m[1])[1], 4.0));
    // çizgi ile daire yayı arasında: merkezler arası r + R
    let l = line(&mut e, [-50.0, 0.0], [50.0, 0.0]);
    let k = add(&mut e, json!({"kind": "sector", "c": [0, 10], "r": 20, "start": -60, "sweep": 120}));
    let m = run(&mut e, json!({"cmd": "fillet", "a": l, "pa": [40, 0], "b": k, "pb": [20, 11], "r": 5})).unwrap();
    let c = f(&e, m[2]);
    assert!(near(c[1].abs(), 5.0) && near(c[3], 5.0), "{c:?}");
    assert!(near((c[0]).hypot(c[1] - 10.0), 25.0), "{c:?}");
    let ends = |e: &Editor, i: u32| {
        let t = Track::of(&e.entity(i).unwrap()).unwrap();
        [t.els[0].at(0.0), t.els[t.els.len() - 1].at(1.0)]
    };
    for i in [m[0], m[1]] {
        assert!(ends(&e, i).iter().any(|p| ends(&e, m[2]).iter().any(|q| (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-9)));
    }
    // açık çoklu çizginin son parçasıyla çizgi
    let p = add(&mut e, path(&[[100.0, 20.0], [100.0, 0.0], [120.0, 0.0]], false));
    let q = line(&mut e, [130.0, 5.0], [130.0, 30.0]);
    let m = run(&mut e, json!({"cmd": "fillet", "a": p, "pa": [115, 0], "b": q, "pb": [130, 25], "r": 5})).unwrap();
    assert!(near(measure(&mut e, m[0], "length"), 20.0 + 25.0));
    close(&f(&e, m[2])[..2], &[125.0, 5.0]);
    // çoklu çizginin bütün köşeleri, tek köşesi; alanlar formülle
    let s = square(&mut e, 0.0, 200.0, 10.0);
    let all = json!({"cmd": "fillet", "a": s, "pa": [0, 0], "b": s, "pb": [0, 0], "r": 2});
    let m = run(&mut e, all.clone()).unwrap();
    assert!(near(measure(&mut e, m[0], "area"), 100.0 - (4.0 - PI) * 4.0));
    e.undo();
    let mut one = all.clone();
    one["index"] = json!(2);
    let m = run(&mut e, one).unwrap();
    assert!(near(measure(&mut e, m[0], "area"), 100.0 - (4.0 - PI)));
    e.undo();
    let mut cut = all;
    cut["chamfer"] = json!([1, 2]);
    let m = run(&mut e, cut.clone()).unwrap();
    assert!(near(measure(&mut e, m[0], "area"), 100.0 - 4.0));
    e.undo();
    cut["index"] = json!(0);
    let m = run(&mut e, cut.clone()).unwrap();
    assert!(near(measure(&mut e, m[0], "area"), 99.0));
    e.undo();
    cut["chamfer"] = json!([11, 2]);
    assert!(run(&mut e, cut).is_err());
}

/// T7.08, T7.09: aynalanan yazı okunur kalır; ölçek ve dönme taban noktasına göredir.
#[test]
fn mirror_rotate_scale() {
    let mut e = new();
    let t = add(&mut e, json!({"kind": "text", "p": [5, 0, 0], "height": 2, "text": "ABC"}));
    let m = run(&mut e, json!({"cmd": "mirror", "ids": [t], "a": [0, 0], "b": [0, 1], "copy": true})).unwrap()[0];
    let (a, b) = (e.entity(t).unwrap(), e.entity(m).unwrap());
    assert!(near(b.f[4].rem_euclid(360.0), 0.0) && near(a.f[3], b.f[3]), "{:?}", b.f);
    let l = line(&mut e, [1.0, 0.0], [2.0, 0.0]);
    let r = run(&mut e, json!({"cmd": "rotate", "ids": [l], "c": [1, 0], "deg": 90, "copy": true})).unwrap()[0];
    close(&f(&e, r), &[1.0, 0.0, 0.0, 1.0, 1.0, 0.0]);
    let r = run(&mut e, json!({"cmd": "scale", "ids": [l], "c": [0, 0], "k": 3, "copy": false})).unwrap()[0];
    close(&f(&e, r), &[3.0, 0.0, 0.0, 6.0, 0.0, 0.0]);
}

/// T7.10: pencerenin içindeki köşeler taşınır, dışındakiler yerinde kalır; bütünü içerideki nesne taşınır.
#[test]
fn stretching() {
    let mut e = new();
    let s = square(&mut e, 0.0, 0.0, 10.0);
    let l = line(&mut e, [10.0, 5.0], [30.0, 5.0]);
    let c = add(&mut e, json!({"kind": "circle", "c": [9, 8], "r": 50}));
    let k = add(&mut e, json!({"kind": "sector", "c": [10, 20], "r": 10, "start": 0, "sweep": 180}));
    let area = [[5, -5], [12, -5], [12, 15], [5, 15]];
    let m = run(&mut e, json!({"cmd": "stretch", "ids": [s, l, c, k], "area": area, "d": [3, 0]})).unwrap();
    assert_eq!(m.len(), 3);
    assert!(near(measure(&mut e, m[0], "area"), 130.0));
    close(&f(&e, m[1]), &[13.0, 5.0, 0.0, 30.0, 5.0, 0.0]);
    assert_eq!(f(&e, m[2])[0], 12.0);
    // yayın bir ucu: açıklığı 180° kalır, yeni çap 20 + 4
    let m = run(&mut e, json!({"cmd": "stretch", "ids": [k], "area": [[19, 19], [21, 19], [21, 21], [19, 21]], "d": [4, 0]})).unwrap();
    close(&f(&e, m[0])[..4], &[12.0, 20.0, 0.0, 12.0]);
    assert!(run(&mut e, json!({"cmd": "stretch", "ids": [k], "area": [[90, 90], [91, 90], [91, 91]], "d": [4, 0]})).is_err());
}

/// T7.11, T7.12: bilinen dönüşümün parametreleri 1e-9 göreli hatayla geri bulunur (büyük koordinatta); artık hata elle.
#[test]
fn alignment_recovers_the_helmert_parameters() {
    let mut e = new();
    let id = line(&mut e, [500_000.0, 4_400_000.0], [500_100.0, 4_400_000.0]);
    let (k, w) = (1.000_25f64, 0.734f64);
    let (a, b) = (k * w.cos(), k * w.sin());
    let go = |p: P2| {
        [a * (p[0] - 500_000.0) - b * (p[1] - 4_400_000.0) + 612_345.678, b * (p[0] - 500_000.0) + a * (p[1] - 4_400_000.0) + 4_512_345.678]
    };
    let from = [[500_000.0, 4_400_000.0], [501_000.0, 4_400_300.0], [500_400.0, 4_401_500.0], [499_100.0, 4_400_900.0]];
    let pairs: Vec<[P2; 2]> = from.iter().map(|p| [*p, go(*p)]).collect();
    for n in [2, 4] {
        let r =
            call(&mut e, json!({"cmd": "align", "ids": [id], "pairs": pairs[..n], "scale": true, "copy": true})).unwrap()["report"].clone();
        let is = |k: &str, v: f64| assert!((r[k].as_f64().unwrap() / v - 1.0).abs() < 1e-9, "{k} {} {v}", r[k]);
        is("a", a);
        is("b", b);
        is("scale", k);
        is("rotation", w.to_degrees());
        assert_eq!(r["m0"].is_null(), n == 2);
    }
    run(&mut e, json!({"cmd": "align", "ids": [id], "pairs": pairs, "scale": false, "copy": false})).unwrap();
    // karenin köşeleri: biri 4 cm yana kayık. Ölçeksiz kipte de artıkların toplamı sıfırdır
    let mut p = [[[0.0, 0.0], [0.0, 0.0]], [[10.0, 0.0], [10.0, 0.0]], [[10.0, 10.0], [10.0, 10.0]], [[0.0, 10.0], [0.0, 10.0]]];
    p[2][1][0] += 0.04;
    let id = line(&mut e, [0.0, 0.0], [10.0, 0.0]);
    let r = call(&mut e, json!({"cmd": "align", "ids": [id], "pairs": p, "scale": true, "copy": true})).unwrap()["report"].clone();
    let v: Vec<P2> = serde_json::from_value(r["residuals"].clone()).unwrap();
    assert!(near(v.iter().map(|v| v[0]).sum(), 0.0) && near(v.iter().map(|v| v[1]).sum(), 0.0));
    // kapalı çözüm: [vv] = δ²(1 − 1/4 − |r|²/Σ|r|²) = 0,0016 · (1 − 1/4 − 50/200)
    let vv: f64 = v.concat().iter().map(|v| v * v).sum();
    assert!((vv / 0.0008 - 1.0).abs() < 1e-9 && (r["m0"].as_f64().unwrap() / 0.0002f64.sqrt() - 1.0).abs() < 1e-9, "{vv}");
}

/// T7.13: üç dizi; kaynağı değişince kopyalar yenilenir, sayı ve aralık sonradan değişir, çözülünce bağsız kalır.
#[test]
fn arrays_stay_associative() {
    let mut e = new();
    let c = add(&mut e, json!({"kind": "circle", "c": [0, 0], "r": 1}));
    let made = run(
        &mut e,
        json!({"cmd": "series", "ids": [c], "path": null, "spec": {"kind": "rect", "rows": 2, "columns": 3, "u": [5, 0], "v": [0, 7]}}),
    )
    .unwrap();
    assert_eq!(made.len(), 5);
    close(&f(&e, made[4]), &[10.0, 7.0, 0.0, 1.0]);
    run(&mut e, json!({"cmd": "grip", "items": [{"id": c, "kind": "radius", "index": 0}], "to": [2, 0]})).unwrap();
    let all = living(&mut e);
    assert!(all.len() == 6 && all.iter().all(|i| near(f(&e, *i)[3], 2.0)));
    let any = all[5];
    let r = call(&mut e, json!({"cmd": "seriesOf", "id": any})).unwrap();
    assert_eq!((r["spec"]["columns"].as_u64(), r["ids"].as_array().unwrap().len()), (Some(3), 6));
    run(&mut e, json!({"cmd": "seriesEdit", "id": any, "spec": {"kind": "rect", "rows": 1, "columns": 4, "u": [6, 0], "v": [0, 0]}}))
        .unwrap();
    let mut x: Vec<f64> = living(&mut e).iter().map(|i| f(&e, *i)[0]).collect();
    x.sort_by(f64::total_cmp);
    assert_eq!(x, [0.0, 6.0, 12.0, 18.0]);
    // bütün dizi dönünce kuralı da döner
    let ids = living(&mut e);
    run(&mut e, json!({"cmd": "rotate", "ids": ids, "c": [0, 0], "deg": 90, "copy": false})).unwrap();
    let any = living(&mut e)[0];
    let s = e.series_of(any).unwrap().clone();
    assert_eq!(s.copies.len(), 3);
    run(&mut e, json!({"cmd": "grip", "items": [{"id": s.sources[0], "kind": "radius", "index": 0}], "to": [3, 0]})).unwrap();
    let last = living(&mut e).iter().map(|i| f(&e, *i)).max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
    close(&last, &[0.0, 18.0, 0.0, 3.0]);
    assert!(e.undo() && e.series().count() == 1);
    // kopyası elle değişince dizi çözülür ve söylenir
    let first = living(&mut e)[0];
    let copy = e.series_of(first).unwrap().copies[0][0];
    let r = call(&mut e, json!({"cmd": "move", "ids": [copy], "d": [1, 0], "copy": false})).unwrap();
    assert_eq!((r["broken"].as_u64(), e.series().count()), (Some(1), 0));
    assert!(e.undo() && e.series().count() == 1);
    let any = living(&mut e)[0];
    run(&mut e, json!({"cmd": "seriesBreak", "id": any})).unwrap();
    assert_eq!((e.series().count(), living(&mut e).len()), (0, 4));

    let mut e = new();
    let l = line(&mut e, [10.0, 0.0], [12.0, 0.0]);
    let polar = |rotate| json!({"cmd": "series", "ids": [l], "path": null, "spec": {"kind": "polar", "c": [0, 0], "count": 4, "step": 90, "rotate": rotate}});
    let m = run(&mut e, polar(true)).unwrap();
    close(&f(&e, m[0]), &[0.0, 10.0, 0.0, 0.0, 12.0, 0.0]);
    e.undo();
    let m = run(&mut e, polar(false)).unwrap();
    close(&f(&e, m[0]), &[-1.0, 11.0, 0.0, 1.0, 11.0, 0.0]);

    let mut e = new();
    let p = add(&mut e, path(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]], false));
    let l = line(&mut e, [0.0, 0.0], [0.0, 1.0]);
    let m =
        run(&mut e, json!({"cmd": "series", "ids": [l], "path": p, "spec": {"kind": "path", "count": 5, "spacing": null, "align": true}}))
            .unwrap();
    close(&f(&e, m[0]), &[5.0, 0.0, 0.0, 5.0, 1.0, 0.0]);
    close(&f(&e, m[3]), &[10.0, 10.0, 0.0, 9.0, 10.0, 0.0]);
    // yol uzayınca öğeler yeniden dağılır
    run(&mut e, json!({"cmd": "vertex", "id": p, "index": 2, "to": [10, 30, 0]})).unwrap();
    let last = living(&mut e).iter().map(|i| f(&e, *i)).filter(|f| f.len() == 6).max_by(|a, b| a[1].total_cmp(&b[1])).unwrap();
    close(&last, &[10.0, 30.0, 0.0, 9.0, 30.0, 0.0]);
}

/// T7.15: toleransla birleştirme, iki nokta arasından kırma; eğri de bölünür.
#[test]
fn join_and_break() {
    let mut e = new();
    let (a, b) = (line(&mut e, [0.0, 0.0], [10.0, 0.0]), line(&mut e, [10.0, 0.04], [10.0, 10.0]));
    assert!(run(&mut e, json!({"cmd": "join", "ids": [a, b]})).is_err());
    let m = run(&mut e, json!({"cmd": "join", "ids": [a, b], "tol": 0.05})).unwrap();
    close(&f(&e, m[0]), &[0.0, 0.0, 0.0, 0.0, 10.0, 0.02, 0.0, 10.0, 10.0, 0.0]);
    let a = line(&mut e, [0.0, 50.0], [10.0, 50.0]);
    let m = run(&mut e, json!({"cmd": "break", "id": a, "a": [3, 51], "b": [7, 49]})).unwrap();
    close(&f(&e, m[0]), &[0.0, 50.0, 0.0, 3.0, 50.0, 0.0]);
    close(&f(&e, m[1]), &[7.0, 50.0, 0.0, 10.0, 50.0, 0.0]);
    // çemberde saat yönünün tersine ilk yerden ikinciye giden parça çıkar
    let c = add(&mut e, json!({"kind": "circle", "c": [0, 100], "r": 10}));
    let m = run(&mut e, json!({"cmd": "break", "id": c, "a": [10, 100], "b": [0, 110]})).unwrap();
    close(&f(&e, m[0])[4..], &[90.0, 0.0]);
    let s = add(&mut e, json!({"kind": "spline", "fit": true, "points": [[0, 200, 0], [10, 210, 0], [20, 200, 0]]}));
    let long = measure(&mut e, s, "length");
    let m = run(&mut e, json!({"cmd": "split", "id": s, "x": 10, "y": 210})).unwrap();
    let sum = measure(&mut e, m[0], "length") + measure(&mut e, m[1], "length");
    assert!(m.len() == 2 && (sum - long).abs() < 1e-4, "{sum} {long}");
}

/// T7.16: köşe ekle, sil; genişlik; düzleştir; ters çevir; çift köşe; aç, kapat.
#[test]
fn polyline_edits() {
    let mut e = new();
    let edit = |e: &mut Editor, id: u32, op: serde_json::Value| run(e, json!({"cmd": "pline", "ids": [id], "op": op}));
    let p = add(
        &mut e,
        json!({"kind": "path", "closed": false, "points": [[0, 0, 0, 0], [10, 0, 0, 1], [10, 4, 0, 0], [0, 4, 0, 0]], "widths": [[1, 2], [3, 4], [5, 6]]}),
    );
    let r = edit(&mut e, p, json!({"op": "reverse"})).unwrap()[0];
    let x = e.entity(r).unwrap();
    close(&x.f, &[0.0, 0.0, 4.0, 0.0, 10.0, 4.0, -1.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
    close(&x.widths.unwrap(), &[6.0, 5.0, 4.0, 3.0, 2.0, 1.0, 0.0, 0.0]);
    let r = edit(&mut e, r, json!({"op": "decurve"})).unwrap()[0];
    assert!(near(measure(&mut e, r, "length"), 24.0));
    let r = edit(&mut e, r, json!({"op": "width", "start": 0.5, "end": 0.5})).unwrap()[0];
    let r = edit(&mut e, r, json!({"op": "width", "start": 1, "end": 0, "index": 1})).unwrap()[0];
    close(&e.entity(r).unwrap().widths.unwrap(), &[0.5, 0.5, 1.0, 0.0, 0.5, 0.5, 0.5, 0.5]);
    // araya giren köşe genişliği böler, silinen köşe kendininkini götürür
    let r = run(&mut e, json!({"cmd": "insertVertex", "id": r, "x": 10, "y": 2})).unwrap()[0];
    close(&e.entity(r).unwrap().widths.unwrap(), &[0.5, 0.5, 1.0, 0.5, 0.5, 0.0, 0.5, 0.5, 0.0, 0.0]);
    let r = run(&mut e, json!({"cmd": "vertex", "id": r, "index": 0, "to": null})).unwrap()[0];
    close(&e.entity(r).unwrap().widths.unwrap(), &[1.0, 0.5, 0.5, 0.0, 0.5, 0.5, 0.0, 0.0]);
    let r = edit(&mut e, r, json!({"op": "close"})).unwrap()[0];
    assert!(edit(&mut e, r, json!({"op": "close"})).is_err());
    edit(&mut e, r, json!({"op": "open"})).unwrap();
    let d = add(&mut e, path(&[[0.0, 0.0], [5.0, 0.0], [5.0, 5.0], [0.0, 5.0]], true));
    let d = run(&mut e, json!({"cmd": "vertex", "id": d, "index": 2, "to": [5, 0.0004, 0]})).unwrap()[0];
    let d = edit(&mut e, d, json!({"op": "clean", "tol": 0.001})).unwrap()[0];
    close(&f(&e, d), &[0.0, 0.0, 0.0, 0.0, 5.0, 0.0, 0.0, 0.0, 5.0, 0.0]);
    assert!(edit(&mut e, d, json!({"op": "clean", "tol": 0.001})).is_err());
}

/// T7.17: yalnız seçilen özellikler aktarılır.
#[test]
fn match_properties() {
    let mut e = new();
    let a =
        run(&mut e, json!({"cmd": "add", "shapes": [path(&[[0.0, 0.0], [1.0, 0.0]], false)], "layer": "KAYNAK", "color": 3})).unwrap()[0];
    let b = line(&mut e, [0.0, 1.0], [1.0, 1.0]);
    let m = run(&mut e, json!({"cmd": "match", "from": a, "ids": [a, b], "what": ["color"]})).unwrap()[0];
    let x = e.entity(m).unwrap();
    assert_eq!((x.color, x.layer.as_deref()), (3, Some("A")));
    let m = run(&mut e, json!({"cmd": "match", "from": a, "ids": [m], "what": ["layer", "linetype", "lineweight"]})).unwrap()[0];
    assert_eq!(e.entity(m).unwrap().layer.as_deref(), Some("KAYNAK"));
}

/// T7.19: rapor çizimi değiştirmez; onaylanan bölümler tek adımda düzelir.
#[test]
fn cleaning() {
    let mut e = new();
    let zero = line(&mut e, [50.0, 50.0], [50.0, 50.0005]);
    let a = line(&mut e, [0.0, 0.0], [10.0, 0.0]);
    let twin = line(&mut e, [10.0, 0.0], [0.0, 0.0]);
    let over = [line(&mut e, [0.0, 5.0], [10.0, 5.0]), line(&mut e, [8.0, 5.0], [20.0, 5.0]), line(&mut e, [19.0, 5.0], [15.0, 5.0])];
    // uç uca değen, kesişen ve başka katmandaki kusur sayılmaz
    line(&mut e, [20.0, 5.0], [30.0, 5.0]);
    line(&mut e, [5.0, -5.0], [5.0, 20.0]);
    call(&mut e, json!({"cmd": "add", "shapes": [path(&[[0.0, 0.0], [10.0, 0.0]], false)], "layer": "B"})).unwrap();
    let v = add(&mut e, path(&[[0.0, 30.0], [10.0, 30.0], [10.0005, 30.0], [10.0, 40.0]], false));
    let n = living(&mut e).len();
    let r = call(&mut e, json!({"cmd": "audit", "visible": [], "tol": 0.001})).unwrap();
    assert_eq!(r, json!({"zero": [zero], "twins": [[a, twin]], "overlaps": [over], "vertices": [[v, 1]]}));
    assert_eq!(living(&mut e).len(), n);
    let m = run(&mut e, json!({"cmd": "clean", "visible": [], "tol": 0.001, "what": ["zero", "twin", "overlap", "vertex"]})).unwrap();
    close(&f(&e, m[0]), &[0.0, 5.0, 0.0, 20.0, 5.0, 0.0]);
    assert_eq!((m.len(), living(&mut e).len()), (2, n - 4));
    let r = call(&mut e, json!({"cmd": "audit", "visible": [], "tol": 0.001})).unwrap();
    assert_eq!(r, json!({"zero": [], "twins": [], "overlaps": [], "vertices": []}));
    assert!(e.undo());
    assert_eq!(living(&mut e).len(), n);
}

/// T7.20: tutamaklar ve sürüklenince olan; sınırdan çok nesnede tutamak yoktur.
#[test]
fn grips() {
    let mut e = new();
    let s = square(&mut e, 0.0, 0.0, 10.0);
    let g = call(&mut e, json!({"cmd": "grips", "ids": [s], "limit": 1})).unwrap();
    let kinds: Vec<&str> = g.as_array().unwrap().iter().map(|g| g["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds.iter().filter(|k| **k == "vertex").count(), 4);
    assert_eq!(kinds.iter().filter(|k| **k == "mid").count(), 4);
    let l = line(&mut e, [50.0, 0.0], [60.0, 0.0]);
    assert_eq!(call(&mut e, json!({"cmd": "grips", "ids": [s, l], "limit": 1})).unwrap(), json!([]));
    let drag = |e: &mut Editor, id: u32, kind: &str, index: usize, to: P2| {
        run(e, json!({"cmd": "grip", "items": [{"id": id, "kind": kind, "index": index}], "to": to})).unwrap()[0]
    };
    let s = drag(&mut e, s, "mid", 1, [14.0, 5.0]);
    assert!(near(measure(&mut e, s, "area"), 140.0));
    let c = add(&mut e, json!({"kind": "circle", "c": [0, 0], "r": 5}));
    let c = drag(&mut e, c, "center", 0, [7.0, 8.0]);
    let c = drag(&mut e, c, "radius", 1, [7.0, 11.0]);
    close(&f(&e, c), &[7.0, 8.0, 0.0, 3.0]);
    // yay: ortası sürüklenince uçları kalır, ucu sürüklenince açıklığı
    let k = add(&mut e, json!({"kind": "sector", "c": [0, 0], "r": 10, "start": 0, "sweep": 180}));
    let m = drag(&mut e, k, "mid", 0, [0.0, 5.0]);
    // uçları (±10, 0), oku 5: r = (100 + 25) / 10
    close(&f(&e, m)[..4], &[0.0, -7.5, 0.0, 12.5]);
    let m = drag(&mut e, m, "vertex", 0, [30.0, 0.0]);
    assert!(near(f(&e, m)[3], 25.0), "{:?}", f(&e, m));
    let x = add(&mut e, json!({"kind": "ellipse", "c": [0, 0], "axis": [10, 0], "ratio": 0.5}));
    let x = drag(&mut e, x, "axis", 1, [0.0, 20.0]);
    let v = f(&e, x);
    assert!(near(v[3].abs(), 0.0) && near(v[4].abs(), 20.0) && near(v[6], 0.5), "{v:?}");
    let p = add(&mut e, json!({"kind": "spline", "fit": true, "points": [[0, 0, 0], [10, 5, 0], [20, 0, 0]]}));
    let p = drag(&mut e, p, "vertex", 1, [10.0, 9.0]);
    assert!(Smooth::of(&e.entity(p).unwrap()).unwrap().nearest([10.0, 9.0]).1 < 1e-9);
    let r = add(&mut e, json!({"kind": "ray", "p": [0, 0, 0], "d": [1, 0], "both": false}));
    let r = drag(&mut e, r, "way", 0, [0.0, 3.0]);
    close(&f(&e, r), &[0.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
    // iki nesnenin aynı yerdeki tutamakları birlikte
    let (a, b) = (line(&mut e, [0.0, 90.0], [5.0, 90.0]), line(&mut e, [5.0, 90.0], [5.0, 95.0]));
    let items = json!([{"id": a, "kind": "vertex", "index": 1}, {"id": b, "kind": "vertex", "index": 0}]);
    let m = run(&mut e, json!({"cmd": "grip", "items": items, "to": [7, 91]})).unwrap();
    assert!(m.len() == 2 && near(f(&e, m[0])[3], 7.0) && near(f(&e, m[1])[0], 7.0));
}

/// T7.25: önizleme bağlı etiketi, taramayı, diziyi ve değişen katmanları sayar.
#[test]
fn preview_reports_what_follows() {
    let mut e = new();
    let s = square(&mut e, 0.0, 0.0, 10.0);
    run(&mut e, json!({"cmd": "label", "ids": [s], "area": true, "height": 1, "digits": 2, "layer": "YAZI", "linked": true})).unwrap();
    run(&mut e, json!({"cmd": "hatch", "ids": [s], "style": {"name": "NET"}, "layer": "TARAMA"})).unwrap();
    let r = call(&mut e, json!({"cmd": "preview", "request": {"cmd": "move", "ids": [s], "d": [5, 5], "copy": false}})).unwrap();
    assert_eq!((&r["labels"], &r["fills"], &r["broken"]), (&json!(1), &json!(1), &json!(0)));
    assert_eq!(r["layers"], json!(["A", "TARAMA", "YAZI"]));
    let r = call(&mut e, json!({"cmd": "preview", "request": {"cmd": "delete", "ids": [s]}})).unwrap();
    assert!(r["broken"].as_u64().unwrap() + r["labels"].as_u64().unwrap() >= 2, "{r}");
    // geri alınmış adımlar önizlemeden sonra da yinelenir
    e.undo();
    call(&mut e, json!({"cmd": "preview", "request": {"cmd": "move", "ids": [s], "d": [5, 5], "copy": false}})).unwrap();
    assert!(e.redo());
    assert_eq!(e.fills().len(), 1);
}
