//! Yakalamanın ve sorgunun yola ve yüzeye dayanan kısmı; çitin dosyaya yazılması.

use pegax_edit::{Fence, FenceMode, Request};
use pegax_project::{Task, Work};
use serde_json::{json, Value};

fn call(w: &Work, v: Value) -> Value {
    let r: Request = serde_json::from_value(v.clone()).unwrap_or_else(|x| panic!("{x}: {v}"));
    w.edit(r).unwrap_or_else(|f| panic!("{f:?}: {v}"))
}
fn snaps(w: &Work, p: [f64; 2], max: f64, more: Value) -> Vec<Value> {
    let mut r = json!({"cmd": "snaps", "x": p[0], "y": p[1], "max": max, "from": null, "visible": []});
    r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    call(w, r).as_array().unwrap().clone()
}
fn of<'a>(v: &'a [Value], kind: &str) -> Option<&'a Value> {
    v.iter().find(|s| s["kind"] == kind)
}
fn far(s: &Value, p: [f64; 2]) -> f64 {
    (s["x"].as_f64().unwrap() - p[0]).hypot(s["y"].as_f64().unwrap() - p[1])
}

const O: [f64; 2] = [465_000.0, 4_204_000.0];

/// Doğu yönünde düz bir yol; başlangıcı 0+400.
fn open() -> Work {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/yol/baglanti.dxf");
    let w = Work::open(file).unwrap().0;
    let ground = &serde_json::to_value(w.terrain().choices()).unwrap()[0]["source"];
    let pi = |x: f64| json!({ "x": O[0] + x, "y": O[1] + 100.0, "r": 0.0, "ls": 0.0 });
    let s = json!({ "ground": ground, "road": {
        "pis": [pi(100.0), pi(700.0)], "pvis": [], "speed": 80.0, "emax": 8.0, "lanes": 3.5, "shoulder": 1.0, "crossfall": 2.5,
        "ditchDepth": 0.0, "widening": false, "interval": 20.0, "start": 400.0,
        // 0+600'de yazılan 1+000 olur
        "equations": [{ "at": 600.0, "ahead": 1000.0 }],
    }});
    let r = serde_json::to_value(w.terrain().update(&serde_json::from_value(s).unwrap())).unwrap();
    assert!((r["road"]["length"].as_f64().unwrap() - 600.0).abs() < 1e-9, "{}", r["road"]);
    w
}

/// T5.08, T5.17.
#[test]
fn round_stations_on_the_axis() {
    let w = open();
    let at = |x: f64, y: f64| [O[0] + x, O[1] + y];
    let station = json!({"kinds": ["station"]});
    let s = |p: [f64; 2], max: f64| of(&snaps(&w, p, max, station.clone()), "station").cloned();
    // 2 m yakalamada adım 5 m: yolun 21,7'si → 0+420
    let v = s(at(121.7, 101.0), 2.0).unwrap();
    assert_eq!((v["label"].as_str(), far(&v, at(120.0, 100.0)) < 1e-6, &v["dir"]), (Some("0+420"), true, &json!(0.0)));
    // yaklaşınca metre, uzaklaşınca 20 m
    assert_eq!(s(at(121.7, 100.0), 0.4).unwrap()["label"], "0+422");
    assert_eq!(s(at(129.0, 100.0), 10.0).unwrap()["label"], "0+420");
    // eşitlikten sonra yazılan km
    assert_eq!(s(at(320.2, 100.0), 2.0).unwrap()["label"], "1+020");
    assert!(s(at(121.7, 103.0), 2.0).is_none() && s(at(50.0, 100.0), 2.0).is_none());

    let place = |km: f64, side: f64| call(&w, json!({"cmd": "station", "at": km, "side": side}));
    let near = |v: &Value, p: [f64; 2]| {
        let q = [v[0].as_f64().unwrap(), v[1].as_f64().unwrap()];
        assert!((q[0] - p[0]).hypot(q[1] - p[1]) < 1e-9, "{v}");
    };
    // doğuya giden yolun sağı güneydir
    near(&place(420.0, 7.5), at(120.0, 92.5));
    near(&place(420.0, -3.0), at(120.0, 103.0));
    near(&place(1050.0, 0.0), at(350.0, 100.0));
    assert!(w.edit(Request::Station { at: 700.0, side: 0.0 }).is_err());
}

/// T5.09, T5.10: kotu olmayan nesnede yüzeyden, olanda nesneden.
#[test]
fn heights_come_from_the_object_or_the_surface() {
    let w = open();
    let p = [O[0] + 333.0, O[1] + 77.0];
    let ground = w.terrain().heights(&[p])[0].unwrap();
    let line = |z: f64| json!({"cmd": "add", "shapes": [{"kind": "path", "points": [[p[0], p[1], z, 0], [p[0] + 3.0, p[1], z, 0]]}]});
    let end = |surface: bool| of(&snaps(&w, p, 0.3, json!({"surface": surface, "kinds": ["end"]})), "end").cloned().unwrap();
    call(&w, line(0.0));
    assert_eq!((&end(false)["z"], &end(false)["from"]), (&json!(0.0), &Value::Null));
    assert_eq!((&end(true)["z"], &end(true)["from"]), (&json!(ground), &json!("surface")));
    call(&w, json!({"cmd": "undo"}));
    call(&w, line(812.5));
    assert_eq!((&end(true)["z"], &end(true)["from"]), (&json!(812.5), &json!("object")));
    // yüzey yakalaması: imlecin yeri, en sonda
    let v = snaps(&w, p, 0.3, json!({"kinds": ["end", "surface"]}));
    assert_eq!(v.len(), 2);
    assert_eq!((&v[1]["kind"], &v[1]["z"]), (&json!("surface"), &json!(ground)));
    // yüzeyin dışında kot da yoktur
    assert!(snaps(&w, [0.0, 0.0], 0.3, json!({"kinds": ["surface"]})).is_empty());
}

#[test]
fn queries_about_the_axis() {
    let w = open();
    let add = |y: f64| {
        let p = [O[0] + 300.0, O[1] + y];
        call(
            &w,
            json!({"cmd": "add", "layer": "BINA", "shapes": [{"kind": "path", "points": [[p[0], p[1], 0, 0], [p[0], p[1] + 5.0, 0, 0]]}]}),
        )["added"][0]
            .clone()
    };
    let (a, _) = (add(119.0), add(121.0));
    let ask = |q: &str| call(&w, json!({"cmd": "ask", "text": q, "visible": []}));
    assert_eq!(ask("katman = BINA ve uzaklık(eksen) < 20")["ids"], json!([a]));
    let r = ask("içinde(eksen)");
    assert_eq!(r["error"], json!({"code": "open", "from": 7, "to": 12}));
}

#[test]
fn a_fence_is_written_to_its_own_file() {
    let w = Work::blank().0;
    call(
        &w,
        json!({"cmd": "add", "layer": "YOL", "shapes": [{"kind": "path", "points": [[-10, 5, 0, 0], [50, 5, 0, 0]]}, {"kind": "point", "p": [100, 100, 0]}]}),
    );
    let path = std::env::temp_dir().join(format!("pegax-cit-{}.dxf", std::process::id()));
    let fence = Fence::Polygon { points: vec![[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 10.0, 0.0], [0.0, 10.0, 0.0]] };
    let n = w.run(Task::Fence { fence, mode: FenceMode::Clip, visible: vec![], path: path.clone() }).unwrap();
    assert_eq!(n, json!(1));
    let d = pegax_io::read_file(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    let e = d.entities.get(0);
    assert_eq!((d.entities.len(), e.f(), d.name(e.layer())), (1, &[0.0, 5.0, 0.0, 20.0, 5.0, 0.0][..], Some("YOL")));
    // asıl çizim değişmez
    assert_eq!(w.editor().on_layers(&[]).len(), 2);
}
