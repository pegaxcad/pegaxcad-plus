//! Pafta çıktısı: açık çizimden, yoldan ve kesit hattından.

use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::Path;

fn work(file: &str) -> Work {
    Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(file)).unwrap().0
}
fn plot(w: &Work, view: &str, settings: Value, path: Option<&Path>) -> Result<Value, String> {
    let task: Task = serde_json::from_value(json!({
        "module": "plot", "path": path,
        "job": { "view": view, "settings": settings, "visible": [], "words": words() }
    }))
    .unwrap();
    w.run(task).map_err(|e| e.code.to_owned())
}
fn words() -> Value {
    let mut w: serde_json::Map<String, Value> = [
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
        "systemName",
    ]
    .iter()
    .map(|k| (k.to_string(), json!(k)))
    .collect();
    w.insert("decimal".into(), json!(","));
    w.into()
}

#[test]
fn sheets_of_a_road() {
    let w = work("sentetik.xml");
    assert_eq!(plot(&w, "plan", json!({ "split": "strip" }), None), Err("plot_road".into()));
    assert_eq!(plot(&w, "profile", json!({}), None), Err("plot_empty".into()));
    assert_eq!(plot(&w, "plan", json!({ "scale": -1.0 }), None), Err("invalid".into()));
    let road = json!({
        "ground": { "kind": "triangles", "layer": 1 },
        "section": { "path": [[465050.0, 4204050.0], [465350.0, 4204250.0]], "station": 100.0, "half": 20.0 }
    });
    // yol yokken kesit hattının kesitleri
    w.current_terrain().update(&serde_json::from_value(road.clone()).unwrap());
    // 360 m'lik hat; 1:1000'de A3'e 350 m sığar
    assert_eq!(plot(&w, "profile", json!({}), None).unwrap()["pages"], 2);
    assert_eq!(plot(&w, "cross", json!({}), None).unwrap()["pages"], 1);
    let mut road = road;
    road["road"] = json!({
        "start": 1200.0, "class": "4", "topo": "mountain",
        "pis": [{ "x": 465040.0, "y": 4204060.0 }, { "x": 465162.0, "y": 4204077.0, "r": 150.0 }, { "x": 465300.0, "y": 4204200.0 }]
    });
    w.current_terrain().update(&serde_json::from_value(road).unwrap());
    let r = w.current_terrain().works().unwrap();
    let path = std::env::temp_dir().join(format!("pegax-cikti-{}.pdf", std::process::id()));
    let out = plot(&w, "plan", json!({ "split": "strip", "scale": 500.0, "title": "Şerit" }), Some(&path)).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let count = bytes.windows(12).filter(|w| w == b"/Type /Page ").count();
    // paftalar ve pafta bölümü
    assert_eq!((out["pages"].as_u64().unwrap() as usize, out["sheets"].as_array().unwrap().len()), (count, count - 1));
    // yolun her noktası bir paftanın içinde
    let corner = |v: &Value, i: usize| [v["corners"][i][0].as_f64().unwrap(), v["corners"][i][1].as_f64().unwrap()];
    for p in &r.works.lines[0] {
        let inside = |v: &Value| {
            (0..4).all(|i| {
                let (a, b) = (corner(v, i), corner(v, (i + 1) % 4));
                (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= -1e-6
            })
        };
        assert!(out["sheets"].as_array().unwrap().iter().any(inside), "{p:?}");
    }
    assert_eq!(plot(&w, "profile", json!({ "paper": "A3" }), None).unwrap()["pages"], 1);
    let cross = plot(&w, "cross", json!({ "crossScale": 100.0, "paper": "A1" }), None).unwrap();
    assert!(cross["pages"].as_u64().unwrap() >= 1 && cross["large"] == 0);
}

#[test]
fn plan_follows_edits() {
    let w = Work::blank().0;
    assert_eq!(plot(&w, "plan", json!({}), None), Err("plot_empty".into()));
    let add =
        json!({ "cmd": "add", "layer": "0", "shapes": [{ "kind": "path", "points": [[0.0, 0.0, 0.0, 0.0], [300.0, 0.0, 0.0, 0.0]] }] });
    w.edit(serde_json::from_value(add).unwrap()).unwrap();
    assert_eq!(plot(&w, "plan", json!({}), None).unwrap()["fit"], 1000.0);
    w.edit(serde_json::from_value(json!({ "cmd": "undo" })).unwrap()).unwrap();
    assert_eq!(plot(&w, "plan", json!({}), None), Err("plot_empty".into()));
}

/// T8.01, T8.05: yazdırılmayan, kapalı ve donuk katman kâğıda girmez; saydamlık kâğıtta da vardır.
#[test]
fn layers_on_paper() {
    let w = Work::blank().0;
    let edit = |v: Value| w.edit(serde_json::from_value(v).unwrap()).unwrap();
    for (layer, x) in [("A", 300.0), ("B", 600.0), ("C", 900.0)] {
        edit(json!({ "cmd": "add", "layer": layer, "shapes": [{ "kind": "path", "points": [[0, 0, 0, 0], [x, 0, 0, 0]] }] }));
    }
    let fit = |visible: Value| {
        let task =
            json!({ "module": "plot", "path": null, "job": { "view": "plan", "settings": {}, "visible": visible, "words": words() } });
        w.run(serde_json::from_value(task).unwrap()).unwrap()["fit"].clone()
    };
    let all = fit(json!([])).as_f64().unwrap();
    assert!(all > fit(json!([true, true, true, false])).as_f64().unwrap());
    edit(json!({ "cmd": "layer", "name": "C", "plot": false }));
    assert_eq!(fit(json!([])), fit(json!([true, true, true, false])));
    edit(json!({ "cmd": "layer", "name": "B", "frozen": true }));
    assert_eq!(fit(json!([])), 1000.0);
    let path = std::env::temp_dir().join(format!("pegax-saydam-{}.pdf", std::process::id()));
    let faded = |w: &Work| {
        plot(w, "plan", json!({}), Some(&path)).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        String::from_utf8_lossy(&bytes).contains("/A60 ")
    };
    assert!(!faded(&w));
    edit(json!({ "cmd": "layer", "name": "A", "transparency": 40 }));
    assert!(faded(&w));
}
