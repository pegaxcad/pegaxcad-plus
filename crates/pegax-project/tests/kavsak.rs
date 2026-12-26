//! Kavşak modülü, örnek çizimde (`referans/sentetik_kavsak.py`): alanlar elle bulunur.

use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::f64::consts::PI;
use std::path::Path;

fn open() -> Work {
    Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/kavsak/yollar.dxf")).unwrap().0
}
fn run(w: &Work, settings: Value, draw: Option<&str>) -> Result<Value, (String, String)> {
    let job = json!({ "do": "solve", "settings": settings, "draw": draw });
    let task: Task = serde_json::from_value(json!({ "module": "junction", "job": job })).unwrap();
    w.run(task).map_err(|e| (e.code.to_owned(), e.detail))
}
fn near(v: &Value, want: f64, tol: f64) {
    assert!((v.as_f64().unwrap() - want).abs() < tol, "{v} {want}");
}
fn at(x: f64) -> Value {
    json!([466_000.0 + x, 4_205_000.0])
}
fn dirs(j: &Value) -> Vec<f64> {
    j["arms"].as_array().unwrap().iter().map(|a| a["dir"].as_f64().unwrap()).collect()
}

#[test]
fn junctions_are_found_and_rounded() {
    let w = open();
    let r = run(&w, json!({ "layer": "yol", "half": 3.5, "radius": 10, "reach": 30 }), None).unwrap();
    let j = r["junctions"].as_array().unwrap();
    assert_eq!(
        j.iter().map(|j| (j["name"].as_str().unwrap(), j["arms"].as_array().unwrap().len())).collect::<Vec<_>>(),
        [("K1", 3), ("K2", 4), ("K3", 3)]
    );
    // T: iki köşe; dört kol: dört köşe
    let corner = 100.0 * (1.0 - PI / 4.0);
    near(&j[0]["area"], 7.0 * 60.0 + 7.0 * 26.5 + 2.0 * corner, 1e-6);
    near(&j[1]["area"], 7.0 * 120.0 - 49.0 + 4.0 * corner, 1e-6);
    for (d, w) in dirs(&j[1]).iter().zip([0.0, 90.0, 180.0, 270.0]) {
        assert!((d - w).abs() < 1e-9);
    }
    // komşu kavşağa yarı yol; uçta çizginin sonu
    let lengths = |j: &Value| j["arms"].as_array().unwrap().iter().map(|a| a["length"].as_f64().unwrap()).collect::<Vec<_>>();
    for (l, w) in lengths(&j[0]).iter().chain(&lengths(&j[1])).zip([75.0, 120.0, 100.0, 75.0, 100.0, 75.0, 100.0]) {
        assert!((l - w).abs() < 1e-6, "{l} {w}");
    }
    // kirişlerle çizilmiş yay: ilk kirişin yönü ve 10 cm sapmaya kadar olan boyu
    let k = &j[2];
    assert!((dirs(k)[0] - (5.0f64 / 300.0 / 2.0).to_degrees()).abs() < 1e-6 && (dirs(k)[2] - 300.0).abs() < 1e-6);
    let straight = lengths(k)[0];
    assert!((5.0..12.0).contains(&straight), "{straight}");
    assert!(k["problem"]["kind"] == "short" && k["problem"]["arm"] == 0, "{}", k["problem"]);
    // T'de yalnız kol yol verir: iki üçgen, 50 km/sa ve 7,5 sn
    assert_eq!(j[0]["arms"].as_array().unwrap().iter().map(|a| a["yields"].as_bool().unwrap()).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!(j[0]["sight"].as_array().unwrap().len(), 2);
    near(&r["sight"], 50.0 / 3.6 * 7.5, 1e-9);
}

#[test]
fn edits_apply_to_their_place() {
    let w = open();
    let edits = json!([
        { "at": at(100.0), "arms": [{ "dir": 90.4, "left": 5.0, "radius": 4.0, "yields": false }] },
        { "at": at(250.0), "kind": "round", "outer": 20 },
        { "at": at(400.0), "kind": "none" },
        { "at": at(300.0), "kind": "round" }
    ]);
    let s = json!({ "layer": "YOL", "reach": 30, "junctions": edits, "apron": 1.5 });
    let r = run(&w, s.clone(), None).unwrap();
    let j = r["junctions"].as_array().unwrap();
    // solu 5 m, solundaki köşe 4 m
    near(&j[0]["area"], 7.0 * 60.0 + 8.5 * 26.5 + (100.0 + 16.0) * (1.0 - PI / 4.0), 1e-6);
    assert_eq!(j[0]["arms"][1]["yields"], false);
    assert_eq!(j[1]["kind"], "round");
    near(&j[1]["islandArea"], PI * 11.5 * 11.5 + 4.0 * 18.0, 1e-6);
    near(&j[1]["speed"], 8.6164 * 14.5f64.powf(0.3673), 1e-6);
    assert!(j[2].get("area").is_none() && j[2].get("problem").is_none());

    // çizilen bordür düzenleyicide tek adımdır ve yayları korunur
    let before = w.editor().doc().entities.len();
    run(&w, s, Some("KAVSAK")).unwrap();
    let e = w.editor();
    let doc = e.doc();
    let count = |l: &str| (before..doc.entities.len()).filter(|i| doc.name(doc.entities.get(*i).layer()) == Some(l)).count();
    // T: 3 + dönel: 4 bordür; ada: orta, 4 ayırıcı ve halka
    assert_eq!((count("KAVSAK_BORDUR"), count("KAVSAK_ADA"), count("KAVSAK_YAZI")), (7, 6, 2));
}

#[test]
fn faults_have_names() {
    let w = open();
    let code = |s: Value, draw| run(&w, s, draw).unwrap_err().0;
    assert_eq!(code(json!({}), None), "cad_layer");
    assert_eq!(code(json!({ "layer": "YOK" }), None), "cad_empty");
    assert_eq!(code(json!({ "layer": "YOL", "half": 0 }), None), "invalid");
    let none = [100.0, 250.0, 400.0].map(|x| json!({ "at": at(x), "kind": "none" }));
    assert_eq!(code(json!({ "layer": "YOL", "junctions": none }), Some("K")), "jun_empty");
}

/// Üstyapı tabakaları yoldan gelir: alan × kalınlık.
#[test]
fn layers_come_from_the_road() {
    let w = open();
    let grid: Vec<Value> = (0..25).map(|i| json!({ "kind": "point", "p": [466_000.0 + 125.0 * (i % 5) as f64 - 50.0, 4_204_800.0 + 125.0 * (i / 5) as f64, 10.0], "name": "", "code": "" })).collect();
    w.edit(serde_json::from_value(json!({ "cmd": "add", "layer": "NOKTA", "color": null, "shapes": grid })).unwrap()).unwrap();
    let road = json!({ "pis": [{ "x": 466_000.0, "y": 4_205_000.0 }, { "x": 466_400.0, "y": 4_205_000.0 }], "layers": [{ "name": "Temel", "thickness": 0.2, "density": 2.2 }] });
    let r = w
        .current_terrain()
        .update(&serde_json::from_value(json!({ "ground": { "kind": "points", "layer": null }, "road": road })).unwrap());
    assert!(r.road.unwrap().problems.is_empty());
    let r = run(&w, json!({ "layer": "YOL" }), None).unwrap();
    let (j, area) = (&r["junctions"][0], r["junctions"][0]["area"].as_f64().unwrap());
    near(&j["layers"][0]["volume"], area * 0.2, 1e-9);
    near(&j["layers"][0]["mass"], area * 0.44, 1e-9);
}
