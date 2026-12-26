//! Bağlı düzenleme (şartname Bölüm 7): etki listesi, taramanın ve dizinin kaynağını izlemesi, projede ve DWG'de taşınması.

use pegax_edit::{Editor, Request};
use pegax_model::Kind;
use pegax_project::Work;
use pegax_terrain::{Reference, Section, Settings, Source};
use serde_json::{json, Value};

fn call(w: &Work, v: Value) -> Result<Value, pegax_edit::Fault> {
    w.edit(serde_json::from_value::<Request>(v.clone()).unwrap_or_else(|x| panic!("{v}: {x}")))
}
fn ok(w: &Work, v: Value) -> Vec<u32> {
    let r = call(w, v.clone()).unwrap_or_else(|x| panic!("{v}: {x:?}"));
    serde_json::from_value(r["added"].clone()).unwrap()
}
fn at<T>(w: &Work, f: impl Fn(&Editor) -> T) -> T {
    f(&w.editor())
}
fn add(w: &Work, layer: &str, shape: Value) -> u32 {
    ok(w, json!({"cmd": "add", "layer": layer, "shapes": [shape]}))[0]
}
fn square(x: f64, y: f64, w: f64) -> Value {
    json!({"kind": "path", "closed": true, "points": [[x, y, 0, 0], [x + w, y, 0, 0], [x + w, y + w, 0, 0], [x, y + w, 0, 0]]})
}
fn living(w: &Work) -> Vec<u32> {
    serde_json::from_value(call(w, json!({"cmd": "all", "visible": []})).unwrap()).unwrap()
}

/// T7.25: onaydan önce hangi hesapların yenileneceği: yalnız yüzeyin kaynağı değişiyorsa.
#[test]
fn effects_are_known_before_the_change() {
    let (w, _) = Work::blank();
    let points: Vec<Value> =
        (0..25).map(|k| json!({"kind": "point", "p": [10 * (k % 5), 10 * (k / 5), 100.0 + (k * 7 % 11) as f64 / 3.0]})).collect();
    let p = ok(&w, json!({"cmd": "add", "layer": "NOKTA", "shapes": points}))[12];
    let c = add(&w, "NOKTA", json!({"kind": "circle", "c": [5, 5], "r": 1}));
    let s = Settings {
        ground: w.current_terrain().choices()[0].source,
        reference: Reference::Level { z: 101.0 },
        section: Section { path: vec![[0.0, 5.0], [40.0, 5.0]], station: None, half: 10.0 },
        ..Default::default()
    };
    assert!(matches!(s.ground, Source::Points { .. }));
    w.terrain().update(&s);
    let effects = |v: Value| call(&w, json!({"cmd": "preview", "request": v})).unwrap()["effects"].clone();
    let all = json!(["surface", "contours", "volume", "sections"]);
    assert_eq!(effects(json!({"cmd": "move", "ids": [p], "d": [1, 1], "copy": false})), all);
    assert_eq!(effects(json!({"cmd": "delete", "ids": [p]})), all);
    // aynı katmandaki daire yüzeye girmez
    assert_eq!(effects(json!({"cmd": "move", "ids": [c], "d": [1, 1], "copy": false})), json!([]));
    w.terrain().update(&Settings { reference: Reference::None, section: Section::default(), ..s });
    assert_eq!(effects(json!({"cmd": "delete", "ids": [p]})), json!(["surface", "contours"]));
}

/// Bağlı taramalar ve diziler, sıfırdan üretilenin aynısıdır; geri alınca ve yineleyince de.
#[test]
fn random_commands_keep_the_bonds() {
    let (w, _) = Work::blank();
    let mut seed = 11u64;
    let mut next = |n: u64| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) % n
    };
    for k in 0..6 {
        let id = add(&w, "SINIR", square(40.0 * k as f64, 0.0, 20.0));
        ok(&w, json!({"cmd": "hatch", "ids": [id], "style": {"name": "ANSI31"}}));
        let c = add(&w, "DİZİ", json!({"kind": "circle", "c": [40 * k, 50], "r": 1}));
        ok(
            &w,
            json!({"cmd": "series", "ids": [c], "path": null, "spec": {"kind": "rect", "rows": 2, "columns": 2, "u": [4, 0], "v": [0, 4]}}),
        );
    }
    let check = |w: &Work| {
        at(w, |e| {
            for id in e.fills().into_keys() {
                assert_eq!(e.refilled(id).unwrap().hatch, e.entity(id).unwrap().hatch);
            }
            for s in e.series() {
                let list: Vec<_> = s.sources.iter().map(|i| e.entity(*i).unwrap()).collect();
                let want = s.spec.copies(&list, None).unwrap().concat();
                for (i, x) in s.copies.iter().flatten().zip(want) {
                    let got = e.entity(*i).unwrap();
                    assert!(got.f.iter().zip(&x.f).all(|(a, b)| (a - b).abs() < 1e-9), "{:?} {:?}", got.f, x.f);
                }
            }
            (e.fills().len(), e.series().count(), e.doc().entities.iter().filter(|e| !e.is_hidden()).count())
        })
    };
    let mut seen = vec![check(&w)];
    let mut tried = 0;
    while seen.len() <= 300 {
        tried += 1;
        assert!(tried < 5000);
        let ids = living(&w);
        let one = ids[next(ids.len() as u64) as usize];
        let two = ids[next(ids.len() as u64) as usize];
        let (x, y) = (next(20) as f64 - 10.0, next(20) as f64 - 10.0);
        let v = match next(9) {
            0 | 1 => json!({"cmd": "grip", "items": [{"id": one, "kind": "vertex", "index": next(4)}], "to": [next(240), next(60)]}),
            2 => json!({"cmd": "grip", "items": [{"id": one, "kind": "radius", "index": 0}], "to": [next(240), next(60)]}),
            3 => json!({"cmd": "move", "ids": [one, two], "d": [x, y], "copy": next(6) == 0}),
            4 => json!({"cmd": "rotate", "ids": ids, "c": [x, y], "deg": 30, "copy": false}),
            5 => json!({"cmd": "props", "ids": [one, two], "color": next(200)}),
            6 if next(4) == 0 => json!({"cmd": "delete", "ids": [one]}),
            7 => json!({"cmd": "scale", "ids": [one], "c": [x, y], "k": 1.1, "copy": false}),
            _ => json!({"cmd": "add", "layer": "SINIR", "shapes": [square(240.0 + x, y, 5.0)]}),
        };
        let before = at(&w, Editor::revision);
        if call(&w, v).is_err() || at(&w, Editor::revision) == before {
            continue;
        }
        seen.push(check(&w));
    }
    for k in (0..300).rev() {
        call(&w, json!({"cmd": "undo"})).unwrap();
        assert_eq!(check(&w), seen[k]);
    }
    for want in &seen[1..] {
        call(&w, json!({"cmd": "redo"})).unwrap();
        assert_eq!(check(&w), *want);
    }
}

/// T6.14: yeni nesneler ve bağlar projede bütünüyle, geometrileri DWG'de gidip gelir. T6.11: yardımcı çizgi çıktıya girmez.
#[test]
fn new_objects_survive_saving() {
    let (w, _) = Work::blank();
    let sq = add(&w, "SINIR", square(0.0, 0.0, 20.0));
    ok(&w, json!({"cmd": "hatch", "ids": [sq], "style": {"name": "ORMAN", "scale": 0.5, "transparency": 40}, "layer": "TARAMA"}));
    let c = add(&w, "DİZİ", json!({"kind": "circle", "c": [40, 50], "r": 1}));
    ok(
        &w,
        json!({"cmd": "series", "ids": [c], "path": null, "spec": {"kind": "polar", "c": [0, 0], "count": 6, "step": 60, "rotate": true}}),
    );
    let mut wide = json!({"kind": "path", "closed": false, "points": [[0, 90, 0, 0], [10, 90, 0, 1], [10, 95, 0, 0]]});
    wide["widths"] = json!([[0.5, 2], [2, 0]]);
    let shapes = json!([
        wide,
        {"kind": "spline", "fit": true, "points": [[0, 100, 0], [10, 105, 0], [20, 95, 0]]},
        {"kind": "spline", "fit": false, "points": [[0, 110, 0], [10, 115, 0], [20, 105, 0], [30, 110, 0], [40, 120, 0]]},
        {"kind": "ellipse", "c": [100, 100], "axis": [10, 5], "ratio": 0.4, "from": 30, "to": 250},
        {"kind": "cloud", "ring": [[60, 0], [90, 0], [90, 20], [60, 20]], "size": 3}
    ]);
    ok(&w, json!({"cmd": "add", "layer": "ŞEKİL", "shapes": shapes}));
    let drawn = |w: &Work| format!("{:?} {:?}", w.drawing().bounds, w.drawing().buckets).len();
    let before = drawn(&w);
    add(&w, "YARDIMCI", json!({"kind": "ray", "p": [5, 5, 0], "d": [1, 2], "both": true}));
    add(&w, "YARDIMCI", json!({"kind": "ray", "p": [5, 5, 0], "d": [-1, 2], "both": false}));
    assert_eq!(drawn(&w), before);
    let id = living(&w)[0];
    ok(&w, json!({"cmd": "lock", "ids": [id], "on": true}));

    let changes = w.origin().changes;
    assert_eq!((changes.fills.len(), changes.series.len()), (1, 1));
    let text = serde_json::to_string(&changes).unwrap();
    let (o, _) = Work::blank();
    o.editor().restore(&serde_json::from_str(&text).unwrap(), true);
    assert_eq!(o.origin().changes, changes);
    // bağ açılınca da sürer
    let circle = at(&o, |e| e.series().next().unwrap().sources[0]);
    ok(&o, json!({"cmd": "grip", "items": [{"id": circle, "kind": "radius", "index": 0}], "to": [45, 50]}));
    let r = |i: &u32| at(&o, |e| e.entity(*i).unwrap()).f[3];
    assert_eq!(
        living(&o).iter().filter(|i| at(&o, |e| e.entity(**i).unwrap().kind) == Kind::Circle && (r(i) - 5.0).abs() < 1e-9).count(),
        6
    );

    let file = std::env::temp_dir().join(format!("pegax-bagli-{}.dwg", std::process::id()));
    w.save(&file).unwrap();
    let back = pegax_io::read_file(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    let kinds = [Kind::Spline, Kind::Ellipse, Kind::Ray, Kind::Hatch, Kind::Circle, Kind::LwPolyline];
    let of = |d: &pegax_model::Document, k: Kind| -> Vec<pegax_model::Entity> {
        d.entities.iter().filter(|e| !e.is_hidden() && !e.is_derived() && e.kind() == k).map(|e| pegax_model::Entity::of(d, &e)).collect()
    };
    for k in kinds {
        let (a, b) = (at(&w, |e| of(e.doc(), k)), of(&back, k));
        assert_eq!(a.len(), b.len(), "{k:?} {a:#?} {b:#?}");
        for (a, b) in a.iter().zip(&b) {
            assert_eq!(a.layer, b.layer);
            if k == Kind::Spline {
                let (p, q) = (pegax_edit::Smooth::of(a).unwrap(), pegax_edit::Smooth::of(b).unwrap());
                let [u, v] = p.domain();
                assert_eq!(p.domain(), q.domain());
                for s in 0..=20 {
                    let t = u + (v - u) * s as f64 / 20.0;
                    assert_eq!(p.at(t), q.at(t));
                }
            } else {
                assert!(a.f.iter().zip(&b.f).all(|(a, b)| (a - b).abs() < 1e-9), "{k:?} {:?} {:?}", a.f, b.f);
            }
            assert_eq!(a.widths.clone().unwrap_or_default()[..], b.widths.clone().unwrap_or_default()[..]);
            assert_eq!(a.hatch.as_ref().map(|h| &h.loops), b.hatch.as_ref().map(|h| &h.loops));
        }
    }
}
