//! Parça dosyaları: yol, yüzey ve kazı kaydedilip başka projede okunur; koordinat sistemi farkı söylenir; çift tıklanan dosya iletilir.

use pegax_project::{Inbox, Task, Work};
use serde_json::{json, Value};
use std::path::PathBuf;

fn data(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(p)
}
fn ask(w: &Work, v: Value) -> Value {
    w.run(serde_json::from_value::<Task>(v).unwrap()).unwrap_or_else(|e| panic!("{e:?}"))
}
fn temp(n: &str) -> PathBuf {
    std::env::temp_dir().join(format!("parca-{}-{n}", std::process::id()))
}

#[test]
fn road_and_dig_keep_their_values_and_say_the_other_system() {
    let w = Work::blank().0;
    let path = temp("a.pegaxyol");
    let road = json!({ "pis": [{ "x": 500000.0, "y": 4400000.0, "r": null }, { "x": 500300.0, "y": 4400100.0, "r": 250.0 }], "pvis": [{ "s": 0.0, "z": 101.5, "l": null }],
        "fixed": [[640.0, 103.25]], "links": [{ "road": 3, "end": true, "grade": 5.0 }], "strata": [{ "name": "Kaya", "depth": 3.0, "surface": 4 }] });
    ask(
        &w,
        json!({ "module": "part", "job": { "do": "save", "path": path, "kind": "road", "name": "Yol 1", "epsg": 5254, "value": road } }),
    );
    let same = ask(&w, json!({ "module": "part", "job": { "do": "read", "path": path, "epsg": 5254 } }));
    assert_eq!((&same["name"], &same["value"]["pis"], &same["value"]["fixed"]), (&json!("Yol 1"), &road["pis"], &road["fixed"]));
    assert_eq!((&same["value"]["links"], &same["value"]["strata"][0]["surface"]), (&json!([]), &Value::Null), "başka nesneye bağ taşınmaz");
    let other = ask(&w, json!({ "module": "part", "job": { "do": "read", "path": path, "epsg": 5255 } }));
    assert_eq!((&other["differs"], &other["epsg"], other.get("value")), (&json!(true), &json!(5254), None), "sessizce eklenmez");
    let moved = ask(&w, json!({ "module": "part", "job": { "do": "read", "path": path, "epsg": 5255, "convert": true } }));
    let p = |v: &Value, i: usize| [v["value"]["pis"][i]["x"].as_f64().unwrap(), v["value"]["pis"][i]["y"].as_f64().unwrap()];
    let want = pegax_crs::by_epsg(5254).unwrap().transform(pegax_crs::by_epsg(5255).unwrap(), 500_300.0, 4_400_100.0);
    assert_eq!(p(&moved, 1), want);
    assert_eq!(moved["value"]["fixed"], road["fixed"], "km ve kot dönüşmez");

    let path = temp("b.pegaxkazi");
    let dig = json!({ "stages": [{ "name": "Temel", "areas": [{ "name": "A", "ring": [[500000.0, 4400000.0, 0.0], [500010.0, 4400000.0, 0.0]], "level": 98.5 }] }], "interval": 1.0 });
    ask(&w, json!({ "module": "part", "job": { "do": "save", "path": path, "kind": "dig", "name": "Kazı", "epsg": 5254, "value": dig } }));
    let back = ask(&w, json!({ "module": "part", "job": { "do": "read", "path": path, "epsg": 5255, "convert": true } }));
    let area = &back["value"]["stages"][0]["areas"][0];
    assert_eq!(area["level"], json!(98.5));
    let want = pegax_crs::by_epsg(5254).unwrap().transform(pegax_crs::by_epsg(5255).unwrap(), 500_010.0, 4_400_000.0);
    assert_eq!(area["ring"][1], json!([want[0], want[1], 0.0]));
    std::fs::write(&path, b"{}").unwrap();
    let e = w
        .run(serde_json::from_value(json!({ "module": "part", "job": { "do": "read", "path": path, "epsg": 5254 } })).unwrap())
        .unwrap_err();
    assert_eq!(e.code, "part_file");
}

#[test]
fn a_surface_carries_its_triangles() {
    let w = Work::open(data("uc_boyut/nesneler.dxf")).unwrap().0;
    let settings = {
        let c = w.terrain().choices();
        json!({ "ground": serde_json::to_value(c[0].source).unwrap() })
    };
    w.update_terrain_latest(&serde_json::from_value(settings).unwrap()).unwrap();
    let path = temp("c.pegaxyuzey");
    ask(
        &w,
        json!({ "module": "part", "job": { "do": "save", "path": path, "kind": "surface", "name": "Zemin 1", "epsg": 5254, "value": { "id": 1, "name": "Zemin 1", "inputs": [] } } }),
    );
    let t = w.terrain().ground().unwrap();
    let empty = Work::blank().0;
    let r = ask(&empty, json!({ "module": "part", "job": { "do": "read", "path": path, "epsg": 5254 } }));
    let settings = json!({ "ground": { "kind": "triangles", "layer": r["layer"] } });
    empty.update_terrain_latest(&serde_json::from_value(settings).unwrap()).unwrap();
    let u = empty.terrain().ground().unwrap();
    assert_eq!((u.m.x.len(), u.m.tri.len()), (t.m.x.len(), t.m.tri.len()));
    let mut z = [&t, &u].map(|t| (0..t.m.x.len()).map(|i| t.m.world(i).map(f64::to_bits)).collect::<Vec<_>>());
    z.iter_mut().for_each(|l| l.sort());
    assert_eq!(z[0], z[1], "köşeler bit bit aynı");
}

#[test]
fn a_double_clicked_part_reaches_the_open_window() {
    let folder = temp("gelen");
    assert!(!Inbox::send(&folder, &temp("x.pegaxyol")), "açık pencere yok");
    let b = Inbox::open(folder.clone()).unwrap();
    b.focus().unwrap();
    assert!(Inbox::send(&folder, &temp("x.pegaxyol")));
    assert_eq!(b.take(), [temp("x.pegaxyol")]);
    assert!(b.take().is_empty());
    drop(b);
    assert!(!Inbox::send(&folder, &temp("x.pegaxyol")), "kapanan pencerenin kilidi düşer");
}
