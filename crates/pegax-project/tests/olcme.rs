//! Ölçme komutları ve koordinat araçları (Bölüm 14 ve 15); beklenen değerler kapalı formüllerden ya da PROJ'dandır.

use pegax_project::measure::bearing;
use pegax_project::{Task, Work};
use serde_json::{json, Value};

fn run(w: &Work, module: &str, job: Value) -> Result<Value, (String, String)> {
    let task: Task = serde_json::from_value(json!({ "module": module, "job": job })).unwrap();
    w.run(task).map_err(|e| (e.code.to_owned(), e.detail))
}
fn add(w: &Work, shape: Value) -> u32 {
    let r = json!({ "cmd": "add", "layer": "0", "shapes": [shape] });
    w.edit(serde_json::from_value(r).unwrap()).unwrap();
    *w.editor().on_layers(&[]).last().unwrap()
}
fn near(v: &Value, want: f64, limit: f64) {
    assert!((v.as_f64().unwrap() - want).abs() < limit, "{v} {want}");
}

/// T14.01: yatay ve eğik uzaklık, kot farkı, eğim.
#[test]
fn distances() {
    let w = Work::blank().0;
    let r = run(
        &w,
        "measure",
        json!({ "do": "path", "points": [[1000, 2000, 100], [1030, 2040, 112], [1030, 2100, 112], [1000, 2100, null]] }),
    )
    .unwrap();
    let l = &r["legs"][0];
    near(&l["flat"], 50.0, 1e-9);
    near(&l["slope"], 2644f64.sqrt(), 1e-9);
    near(&l["grade"], 24.0, 1e-9);
    near(&l["azimuth"], 0.75f64.atan().to_degrees() / 0.9, 1e-9);
    assert_eq!((&l["de"], &l["dn"], &l["dz"]), (&json!(30.0), &json!(40.0), &json!(12.0)));
    near(&r["flat"], 140.0, 1e-9);
    // kotu bilinmeyen nokta eğik toplamı da bilinmez kılar
    assert!(r["slope"].is_null() && r["legs"][2]["dz"].is_null());
}

/// T14.02, T14.03: iki delikli alan; 1 km²'nin elipsoit alanı.
#[test]
fn areas() {
    let w = Work::blank().0;
    let square = |x: f64, y: f64, a: f64| json!([[x, y, 0], [x + a, y, 0], [x + a, y + a, 0], [x, y + a, 0]]);
    let hole = add(&w, json!({ "kind": "circle", "c": [500_050, 4_400_050], "r": 10 }));
    let parts = json!([{ "ring": square(5e5, 4.4e6, 100.0) }, { "ring": square(500_010.0, 4_400_010.0, 5.0), "minus": true }, { "ids": [hole], "minus": true }]);
    let r = run(&w, "measure", json!({ "do": "area", "parts": parts, "crs": 5254 })).unwrap();
    let want = 10_000.0 - 25.0 - std::f64::consts::PI * 100.0;
    near(&r["area"], want, 1e-6);
    // orta meridyende ölçek 1: elipsoit alanı düzlemdekiyle birdir
    near(&r["ellipsoid"], want, 1e-3);
    // PROJ'un jeodezik alanları (crates/pegax-crs/tests/alan.txt)
    for (x, y, want) in [(499_500.0, 4_399_500.0, 999_999.997_954), (620_000.0, 4_400_000.0, 999_642.708_135)] {
        let r = run(&w, "measure", json!({ "do": "area", "parts": [{ "ring": square(x, y, 1000.0) }], "crs": 5254 })).unwrap();
        near(&r["ellipsoid"], want, 1e-3);
        near(&r["area"], 1e6, 1e-6);
    }
    let open = add(&w, json!({ "kind": "path", "points": [[0, 0, 0, 0], [5, 0, 0, 0]], "closed": false }));
    assert_eq!(run(&w, "measure", json!({ "do": "area", "parts": [{ "ids": [open] }], "crs": 0 })).unwrap_err().0, "measure_open");
}

/// T14.07: hızlı ölç dört yönde en yakın çizgiyi, dik uzaklığı ve içinde durulan alanı verir.
#[test]
fn surroundings() {
    let w = Work::blank().0;
    add(&w, json!({ "kind": "path", "closed": true, "points": [[0, 0, 0, 0], [40, 0, 0, 0], [40, 30, 0, 0], [0, 30, 0, 0]] }));
    add(&w, json!({ "kind": "circle", "c": [10, 10], "r": 2 }));
    // uzantısı ışını kesen ama kendisi kesmeyen çizgi sayılmaz
    add(&w, json!({ "kind": "path", "closed": false, "points": [[20, 5, 0, 0], [25, 5, 0, 0]] }));
    let at = |x: f64, y: f64| run(&w, "measure", json!({ "do": "around", "at": [x, y], "reach": 35, "visible": [] })).unwrap();
    let r = at(15.0, 10.0);
    for (v, want) in r["sides"].as_array().unwrap().iter().zip([25.0, 20.0, 3.0, 10.0]) {
        near(v, want, 1e-9);
    }
    near(&r["near"]["distance"], 3.0, 1e-9);
    near(&r["area"], 1200.0, 1e-9);
    // erişimin dışındaki yönde değer yoktur
    let r = at(-10.0, 10.0);
    assert_eq!((r["sides"][0].as_f64(), &r["sides"][2], &r["area"]), (Some(10.0), &Value::Null, &Value::Null));
}

/// T14.04: dört bölgede ve eksenlerde semt.
#[test]
fn bearings() {
    let a = 0.75f64.atan().to_degrees() / 0.9;
    for (dx, dy, want) in [
        (30.0, 40.0, a),
        (30.0, -40.0, 200.0 - a),
        (-30.0, -40.0, 200.0 + a),
        (-30.0, 40.0, 400.0 - a),
        (0.0, 1.0, 0.0),
        (1.0, 0.0, 100.0),
        (0.0, -1.0, 200.0),
        (-1.0, 0.0, 300.0),
    ] {
        let (g, d) = bearing([465_000.0, 4_204_000.0], [465_000.0 + dx, 4_204_000.0 + dy]);
        assert!((g - want).abs() < 1e-9 && (d - f64::hypot(dx, dy)).abs() < 1e-9, "{dx} {dy}: {g}");
    }
}

/// T14.05, T13.10: ters hesap, nokta bilgisi, aplikasyon listesi.
#[test]
fn named_points() {
    let w = Work::blank().0;
    for (n, x, y, z) in [("P12", 1000.0, 2000.0, 100.0), ("P47", 1300.0, 1600.0, 90.0), ("P50", 1000.0, 2200.0, 101.0)] {
        add(&w, json!({ "kind": "point", "p": [x, y, z], "name": n, "code": "A" }));
    }
    let r = run(&w, "measure", json!({ "do": "inverse", "from": "P12", "to": "p47" })).unwrap();
    near(&r["distance"], 500.0, 1e-9);
    near(&r["azimuth"], 200.0 - 0.75f64.atan().to_degrees() / 0.9, 1e-9);
    assert_eq!(r["dz"], json!(-10.0));
    assert_eq!(
        run(&w, "measure", json!({ "do": "inverse", "from": "P12", "to": "yok" })).unwrap_err(),
        ("measure_name".into(), "yok".into())
    );
    let r = run(&w, "measure", json!({ "do": "at", "at": [1001, 2001], "crs": 0, "visible": [] })).unwrap();
    assert_eq!((&r["near"]["name"], &r["z"]), (&json!("P12"), &Value::Null));
    let r = run(&w, "measure", json!({ "do": "stakeout", "station": "P12", "back": "P50", "ids": [], "visible": [] })).unwrap();
    assert_eq!((r["rows"].as_array().unwrap().len(), &r["rows"][0]["name"]), (1, &json!("P47")));
    near(&r["rows"][0]["angle"], 200.0 - 0.75f64.atan().to_degrees() / 0.9, 1e-9);
}

/// T15.03, T15.07: liste dönüşümü, geoit, seçilen parametre seti ve doğruluğu; dilim değişimi.
#[test]
fn coordinates_are_converted() {
    let w = Work::blank().0;
    let one = |from: i32, to: i32, p: Value, shifts: Value, geoid: i32| {
        run(&w, "measure", json!({ "do": "convert", "points": [p], "from": from, "to": to, "shifts": shifts, "geoid": geoid })).unwrap()
    };
    let r = one(4326, 5254, json!(["A", 39.0, 30.0, 1000.0]), json!([]), 1);
    let n = pegax_geoid::undulation(39.0, 30.0).unwrap().0;
    near(&r["points"][0]["z"], 1000.0 - n, 1e-9);
    near(&r["points"][0]["at"][0], 500_000.0, 1e-6);
    near(&r["points"][0]["scale"], 1.0, 1e-9);
    assert!(r["accuracy"].is_null());
    // kütüphanenin seçimi EPSG:1784 (2 m); başka set seçilince sonuç değişir ve doğruluğu yazılır
    let p = json!(["B", 540_000, 4_420_000, null]);
    let (a, b) = (one(2320, 5254, p.clone(), json!([]), 0), one(2320, 5254, p, json!([1133]), 0));
    assert_eq!((&a["accuracy"], &b["accuracy"]), (&json!(2.0), &json!(10.0)));
    let d = (0..2).map(|k| a["points"][0]["at"][k].as_f64().unwrap() - b["points"][0]["at"][k].as_f64().unwrap());
    let d = d.map(|v| v * v).sum::<f64>().sqrt();
    assert!((1.0..30.0).contains(&d), "{d}");
    let s = run(&w, "measure", json!({ "do": "shifts", "crs": 2320 })).unwrap();
    let chosen: Vec<_> = s["sets"].as_array().unwrap().iter().filter(|s| s["chosen"] == true).map(|s| s["code"].clone()).collect();
    assert_eq!((&s["datum"], chosen), (&json!("ED50"), vec![json!(1784)]));
    // aynı datumda dilim değişimi: doğruluk kaybı yok
    assert!(one(5254, 5255, json!(["C", 600_000, 4_400_000, null]), json!([]), 0)["accuracy"].is_null());

    add(&w, json!({ "kind": "path", "points": [[600_000, 4_400_000, 0, 0], [600_100, 4_400_000, 0, 0]], "closed": false }));
    run(&w, "measure", json!({ "do": "move", "from": 5254, "to": 5255, "shifts": [] })).unwrap();
    let f = |e: i32| pegax_crs::by_epsg(e).unwrap();
    let q = f(5254).transform(f(5255), 600_100.0, 4_400_000.0);
    let e = w.editor();
    let x = e.entity(e.on_layers(&[])[0]).unwrap();
    let n = x.f.len();
    assert!((x.f[n - 3] - q[0]).abs() < 1e-9 && (x.f[n - 2] - q[1]).abs() < 1e-9 || (x.f[3] - q[0]).abs() < 1e-9, "{x:?}");
}
