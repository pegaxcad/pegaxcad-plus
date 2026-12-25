//! Yol ekranı, tasarımdaki örnekle (`referans/sentetik_yol.py`): geometri tasarımın verdiği sayılardır, hacimler onun formülle
//! tanımlı arazisinde bulduklarıdır (bizimki 20 m'lik üçgen ağda, KGM deveriyle).

use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::Path;

const O: [f64; 2] = [465_000.0, 4_204_000.0];

fn open() -> (Work, Value) {
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/yol/baglanti.dxf")).unwrap().0;
    let ground = &serde_json::to_value(w.terrain().choices()).unwrap()[0]["source"];
    let pi = |x: f64, y: f64| json!({ "x": O[0] + x, "y": O[1] + y, "r": 350.0, "ls": 90.0 });
    let end = 1_364.245_210_397_623_6;
    let road = json!({
        "pis": [pi(0.0, 0.0), pi(620.0, 330.0), pi(1250.0, 60.0)],
        "pvis": [{ "s": 0.0, "z": 943.0 }, { "s": end / 2.0, "z": 942.0, "l": 200.0 }, { "s": end, "z": 955.9 }],
        "speed": 80.0, "emax": 8.0, "lanes": 3.5, "shoulder": 1.0, "crossfall": 2.5, "ditchDepth": 0.0, "widening": false, "interval": 20.0,
    });
    (w, json!({ "ground": ground, "road": road }))
}
fn update(w: &Work, s: &Value) -> Value {
    serde_json::to_value(w.terrain().update(&serde_json::from_value(s.clone()).unwrap())).unwrap()["road"].take()
}
fn run(w: &Work, job: Value) -> Result<Value, String> {
    let task: Task = serde_json::from_value(json!({ "module": "road", "job": job })).unwrap();
    w.run(task).map_err(|e| e.code.to_owned())
}
#[track_caller]
fn near(v: &Value, want: f64, tol: f64) {
    assert!((v.as_f64().unwrap() - want).abs() < tol, "{v} {want}");
}

#[test]
fn numbers_of_the_design_example() {
    let (w, s) = open();
    assert_eq!(run(&w, json!({ "do": "draw" })), Err("road_none".into()));
    let r = update(&w, &s);
    let c = &r["curves"][0];
    // tasarım klotoidi iki terimli seriyle açar
    near(&r["length"], 1364.2452, 1e-3);
    near(&c["t"], 213.2158, 1e-3);
    near(&c["delta"], 0.894_011_591_796_612_3, 1e-9);
    for (k, want) in [("ts", 489.1374), ("sc", 579.1374), ("cs", 802.0414), ("st", 892.0414)] {
        near(&c[k], want, 1e-3);
    }
    near(&r["cut"], 22_668.7, 230.0);
    near(&r["fill"], 40_009.8, 400.0);
    let rules: Vec<_> = r["passed"].as_array().unwrap().iter().map(|p| p["rule"].as_str().unwrap()).collect();
    assert_eq!(rules, ["radiusSmall", "spiralParameter", "gradeSteep", "sagSharp"]);
    near(&r["passed"][1]["values"][0], 177.4824, 1e-3);
    near(&r["passed"][3]["values"][0], 91.56, 0.01);
}

#[test]
fn balance_lands_where_the_design_does() {
    let (w, mut s) = open();
    update(&w, &s);
    let b = run(&w, json!({ "do": "balance", "pvi": 1 })).unwrap();
    near(&b["pvis"][1]["z"], 940.6, 0.1);
    assert_eq!((&b["pvis"][0]["z"], &b["pvis"][2]["z"], &b["pvis"][1]["l"]), (&json!(943.0), &json!(955.9), &json!(200.0)));
    s["road"]["pvis"] = b["pvis"].clone();
    let r = update(&w, &s);
    // 1 cm'nin hacmi: platform ve şevler ~1364 m · 15 m · 1 cm / 2
    near(&r["balance"], 0.0, 120.0);
}

#[test]
fn contours_stakes_and_drawing() {
    let (w, s) = open();
    update(&w, &s);
    let c = run(&w, json!({ "do": "contours" })).unwrap();
    let v: Vec<f64> = c["view"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
    assert!(v[0] < O[0] && v[2] > O[0] + 1250.0 && v[3] > O[1] + 330.0);
    assert!(c["contours"]["lines"].as_array().unwrap().len() > 10);

    let t = run(&w, json!({ "do": "stakes", "step": 50.0 })).unwrap();
    let t = t.as_array().unwrap();
    let names: Vec<_> = t.iter().filter_map(|s| s["name"].as_str()).filter(|n| !n.is_empty()).collect();
    assert_eq!(names, ["TS", "SC", "PVC", "PVT", "CS", "ST"]);
    near(&t[0]["p"][0], O[0], 1e-9);
    // semt: atan2(620, 330)
    near(&t[0]["azimuth"], 620f64.atan2(330.0).to_degrees() / 0.9, 1e-9);
    assert!(run(&w, json!({ "do": "stakes", "step": 0.0 })).is_err());

    let before = w.editor().doc().entities.len();
    let n = run(&w, json!({ "do": "draw" })).unwrap()["count"].as_u64().unwrap() as usize;
    let mut e = w.editor();
    assert_eq!(e.doc().entities.len(), before + n);
    let layer = |e: &pegax_edit::Editor, n: &str| e.doc().layers.iter().find(|l| l.name == n).map(|l| l.color as u32);
    assert_eq!((layer(&e, "YOL_EKSEN"), layer(&e, "YOL_SEV"), layer(&e, "0").is_some()), (Some(0xFFFF_0000), Some(0xFF00_FF00), true));
    assert!(e.undo() && !e.undo());
}
