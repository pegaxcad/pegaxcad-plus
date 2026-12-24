//! Kübaj, temel kazısı ve arazi düzenleme, örnek sahada (`referans/sentetik_kazi.py`): sonuçlar kapalı formüllerden ve
//! tasarımdaki örnek hesaplardan bilinir.

use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::Path;

const O: [f64; 2] = [465_000.0, 4_204_000.0];

fn open() -> Work {
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/kazi/saha.dxf")).unwrap().0;
    let choice = &serde_json::to_value(w.terrain().choices()).unwrap()[0]["source"];
    let s = json!({ "ground": choice, "reference": { "kind": "level", "z": 923.5 } });
    assert!(w.terrain().update(&serde_json::from_value(s).unwrap()).surface.is_some());
    w
}
fn run(w: &Work, job: Value) -> Result<Value, String> {
    let task: Task = serde_json::from_value(json!({ "module": "site", "job": job })).unwrap();
    w.run(task).map_err(|e| e.code.to_owned())
}
#[track_caller]
fn near(v: &Value, want: f64, tol: f64) {
    assert!((v.as_f64().unwrap() - want).abs() < tol, "{v} {want}");
}
/// Çizimdeki kapalı çizgi, adıyla.
fn area(w: &Work, name: &str) -> Value {
    let r = run(w, json!({ "do": "shapes" })).unwrap();
    let s = r["shapes"].as_array().unwrap().iter().find(|s| s["name"] == name).unwrap_or_else(|| panic!("{name}: {r}"));
    json!({ "name": name, "ring": s["ring"] })
}
/// Katmanlardaki nesne sayıları.
fn layers(w: &Work, prefix: &str) -> Vec<String> {
    let e = w.editor();
    let mut l: Vec<String> = e.doc().layers.iter().map(|l| l.name.clone()).filter(|n| n.starts_with(prefix)).collect();
    l.sort();
    l
}

#[test]
fn closed_lines_take_the_name_inside() {
    let w = open();
    let r = run(&w, json!({ "do": "shapes" })).unwrap();
    let names: Vec<_> =
        r["shapes"].as_array().unwrap().iter().map(|s| (s["name"].as_str().unwrap(), s["area"].as_f64().unwrap().round())).collect();
    assert_eq!(names, [("102/1", 15000.0), ("101/1", 1200.0), ("P1", 1000.0), ("P2", 1000.0), ("P3", 770.0), ("TEMEL", 384.0)]);
}

/// Düzlem zemin, 40 × 30 parsel: z = 924 + 0,05(x−20) − 0,02(y−15).
#[test]
fn volume_of_a_plane() {
    let w = open();
    let settings = |more: Value| {
        let mut s = json!({ "area": area(&w, "101/1"), "step": 10.0 });
        s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        s
    };
    let r = run(&w, json!({ "do": "volume", "settings": settings(json!({ "level": 922.0 })), "draw": null })).unwrap();
    near(&r["cut"], 2400.0, 1e-5);
    near(&r["fill"], 0.0, 1e-9);
    near(&r["balanced"], 924.0, 1e-7);
    // 30 m'de 10 m'lik dört kesit; alan doğrusal, yöntem kesin
    near(&r["check"]["cut"], 2400.0, 1e-2);
    assert_eq!(r["check"]["count"], 4);
    // ortadan geçen kesit: 40 m · 2 m
    near(&r["section"]["cut"], 80.0, 1e-6);
    // kot verilmezse dengeli kot
    let r = run(&w, json!({ "do": "volume", "settings": settings(json!({})), "draw": null })).unwrap();
    near(&r["level"], 924.0, 1e-9);
    assert!((r["cut"].as_f64().unwrap() - r["fill"].as_f64().unwrap()).abs() < 1e-6 && r["zero"].as_array().unwrap().len() == 1);
    // arazi panelindeki karşılaştırma: 923,5 kotu
    let draw = json!({ "layer": "KUBAJ", "lines": ["Kazı 1", "Dolgu 2"] });
    let r = run(&w, json!({ "do": "volume", "settings": settings(json!({ "reference": true })), "draw": draw })).unwrap();
    near(&r["level"], 923.5, 1e-12);
    near(&(r["cut"].as_f64().unwrap() - r["fill"].as_f64().unwrap()).into(), 600.0, 1e-5);
    assert_eq!(layers(&w, "KUBAJ_"), ["KUBAJ_KESIT", "KUBAJ_SIFIR", "KUBAJ_SINIR", "KUBAJ_YAZI"]);
}

#[test]
fn pit_of_the_design_example() {
    let w = open();
    let soils = json!([{ "name": "Bitkisel", "to": 0.3, "swell": 1.25 }, { "name": "Toprak", "to": 2.5, "swell": 1.25 }, { "name": "Kaya", "to": null, "swell": 1.5 }]);
    let mut s = json!({ "foundation": area(&w, "TEMEL"), "parcel": area(&w, "101/1"), "level": 921.2, "soils": soils });
    let r = run(&w, json!({ "do": "pit", "settings": s, "draw": { "layer": "KAZI", "lines": ["V"] } })).unwrap();
    near(&r["volume"], 1709.7, 3.0);
    near(&r["bottom"], 921.1, 1e-9);
    near(&r["baseArea"], 468.0, 1e-6);
    near(&r["topArea"], 861.1, 3.0);
    assert_eq!((&r["over"], &r["clipped"]), (&json!([]), &json!(false)));
    assert_eq!(layers(&w, "KAZI_"), ["KAZI_KESIT", "KAZI_PALYE", "KAZI_TABAN", "KAZI_TARAMA", "KAZI_TEMEL", "KAZI_UST", "KAZI_YAZI"]);
    s["level"] = json!(919.0);
    let r = run(&w, json!({ "do": "pit", "settings": s, "draw": null })).unwrap();
    assert!(!r["over"].as_array().unwrap().is_empty());
    // kesit seti: 5 m aralıkla, PDF
    let words: Value = [
        "project",
        "title",
        "owner",
        "drawn",
        "checked",
        "approved",
        "date",
        "scale",
        "system",
        "sheet",
        "key",
        "north",
        "profile",
        "cross",
        "horizontal",
        "vertical",
        "station",
        "ground",
        "design",
        "formation",
        "difference",
        "grade",
        "curves",
        "offset",
        "cut",
        "fill",
        "strip",
        "decimal",
        "systemName",
    ]
    .iter()
    .map(|k| (k.to_string(), json!(k)))
    .collect::<serde_json::Map<_, _>>()
    .into();
    let path = std::env::temp_dir().join(format!("pegax-kesit-{}.pdf", std::process::id()));
    let r = run(&w, json!({ "do": "sections", "settings": s, "sheet": {}, "words": words, "path": path })).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert!(r["sections"].as_u64().unwrap() >= 12 && bytes.starts_with(b"%PDF"), "{r}");
    s["foundation"] = json!({ "name": "", "ring": [] });
    assert_eq!(run(&w, json!({ "do": "pit", "settings": s, "draw": null })), Err("site_shape".into()));
}

#[test]
fn grading_of_the_design_example() {
    let w = open();
    let pad = |name: &str, z: f64| json!({ "name": name, "ring": area(&w, name)["ring"], "z": z, "fall": 180.0 });
    let mut s = json!({ "pads": [pad("P1", 102.0), pad("P2", 108.5), pad("P3", 110.5)], "parcel": area(&w, "102/1") });
    let r = run(&w, json!({ "do": "grading", "settings": s, "fast": false, "draw": { "layer": "TERAS", "lines": ["K"] } })).unwrap();
    // 5 m'lik üçgenler eğri yüzeyin birkaç mm altında ya da üstünde
    near(&r["cut"], 2429.6, 15.0);
    near(&r["fill"], 1712.4, 15.0);
    assert_eq!((&r["overlap"], &r["wall"]["height"]), (&json!([]), &json!(0.0)));
    near(&r["outside"]["area"], 0.0, 1e-9);
    near(&r["gate"][0], O[0] + 280.0, 1e-6);
    near(&r["gate"][1], O[1] + 5.0, 1e-6);
    // tasarımdaki taşıma: P1 → P2 945, P3 → P2 756, P1 → döküm 717
    let moved = |a: Value, b: Value| {
        let m = r["moves"].as_array().unwrap().iter().find(|m| m["from"] == a && m["to"] == b).unwrap_or_else(|| panic!("{}", r["moves"]));
        m["volume"].as_f64().unwrap().into()
    };
    near(&moved(json!(0), json!(1)), 945.0, 15.0);
    near(&moved(json!(2), json!(1)), 756.0, 15.0);
    near(&moved(json!(0), Value::Null), 717.0, 15.0);
    assert_eq!(r["stages"].as_array().unwrap().len(), 101);
    // zeminin (x ≤ 360, y ≥ 0) dışında tasarım eğrisi yoktur
    for l in r["new"]["lines"].as_array().unwrap().iter().flat_map(|l| l["points"].as_array().unwrap()) {
        assert!(l[0].as_f64().unwrap() <= O[0] + 360.0 && l[1].as_f64().unwrap() >= O[1] - 20.0, "{l}");
    }
    assert_eq!(layers(&w, "TERAS_"), ["TERAS_EGRI", "TERAS_KESIT", "TERAS_PLATFORM", "TERAS_SEV", "TERAS_YAZI"]);
    let by = run(&w, json!({ "do": "balance", "settings": s })).unwrap()["by"].as_f64().unwrap();
    for p in s["pads"].as_array_mut().unwrap() {
        p["z"] = json!(p["z"].as_f64().unwrap() + by);
    }
    let r = run(&w, json!({ "do": "grading", "settings": s, "fast": false, "draw": null })).unwrap();
    let net = r["cut"].as_f64().unwrap() - r["fill"].as_f64().unwrap();
    assert!(by > 0.0 && net.abs() < 40.0, "{by} {net}");
}
