//! Yol araçlarının çizimle bağı: çizgiden eksen, sıfır çizgisi, ölçüden eksen, bölme ve birleştirme, plandan tip, kamulaştırma, as-built.

use pegax_calc::alignment::{Alignment, Pi};
use pegax_edit::{path, text};
use pegax_model::{Entity, Kind};
use pegax_project::{Task, Work};
use serde_json::{json, Value};

type P2 = [f64; 2];
fn run(w: &Work, job: Value) -> Result<Value, String> {
    let t: Task = serde_json::from_value(json!({ "module": "road", "job": job })).unwrap();
    w.run(t).map_err(|e| e.code.to_owned())
}
fn near(a: &Value, b: f64, by: f64, what: &str) {
    let a = a.as_f64().unwrap_or_else(|| panic!("{what}: {a}"));
    assert!((a - b).abs() <= by, "{what}: {a} beklenen {b}");
}
fn on(mut e: Entity, layer: &str) -> Entity {
    e.layer = Some(layer.into());
    e
}
fn poly(p: &[P2], closed: bool, layer: &str) -> Entity {
    on(path(&p.iter().map(|p| [p[0], p[1], 0.0, 0.0]).collect::<Vec<_>>(), closed).unwrap(), layer)
}
fn write(p: P2, s: &str, layer: &str) -> Entity {
    on(text([p[0], p[1], 0.0], 1.0, 0.0, s, [0, 0]), layer)
}
fn add(w: &Work, list: &[Entity]) -> Vec<u32> {
    w.editor().commit(vec![], list).unwrap()
}
/// 300 m düz, 200 m yarıçaplı sola kurp, 300 m düz.
fn axis() -> Alignment {
    let pi = |x: f64, y: f64, r| Pi { x, y, r: Some(r), ls: Some(0.0), ..Default::default() };
    Alignment::new(&[pi(0.0, 0.0, 0.0), pi(400.0, 0.0, 200.0), pi(400.0 + 240.0, 320.0, 0.0)], || 1.0, |_| 0.0).unwrap()
}
/// Eksen: doğru, yay, doğru; ortadaki parça ters çizilmiş.
fn drawn(a: &Alignment) -> Vec<Entity> {
    let c = &a.curves[0];
    let (p, q) = (a.at(c.ts), a.at(c.st));
    let bulge = c.dir * pegax_geom::math::sin(c.delta / 4.0) / pegax_geom::math::cos(c.delta / 4.0);
    let arc = path(&[[q.p[0], q.p[1], 0.0, -bulge], [p.p[0], p.p[1], 0.0, 0.0]], false).unwrap();
    vec![poly(&[a.at(0.0).p, p.p], false, "EKSEN"), on(arc, "EKSEN"), poly(&[q.p, a.at(a.length).p], false, "EKSEN")]
}
fn layer(w: &Work, name: &str) -> Value {
    json!(w.current_terrain().choices().iter().find(|c| c.layer == name).unwrap().source)["layer"].clone()
}
/// 20 m aralıklı noktalardan zemin.
fn ground(w: &Work, z: impl Fn(P2) -> f64) {
    let p = (0..60 * 40).map(|k| [(k % 60) as f64 * 20.0 - 200.0, (k / 60) as f64 * 20.0 - 200.0]);
    add(w, &p.map(|p| on(Entity::new(Kind::Point, vec![p[0], p[1], z(p)], vec![]), "ZEMIN")).collect::<Vec<_>>());
}

#[test]
fn the_axis_comes_from_the_drawing() {
    let w = Work::blank().0;
    let a = axis();
    let ids = add(&w, &drawn(&a));
    let r = run(&w, json!({ "do": "fromLines", "ids": ids })).unwrap();
    let pis = r["pis"].as_array().unwrap();
    assert_eq!((pis.len(), &r["arcs"]), (3, &json!(1)));
    near(&pis[1]["x"], 400.0, 1e-6, "some");
    near(&pis[1]["r"], 200.0, 1e-6, "yarıçap");
    // arada boşluk olan çizgiler
    let far = add(&w, &[poly(&[[900.0, 0.0], [950.0, 0.0]], false, "EKSEN")]);
    assert_eq!(run(&w, json!({ "do": "fromLines", "ids": [ids[0], far[0]] })), Err("road_apart".into()));

    // ölçülmüş noktalar, karışık sırada
    let n = 40;
    let mut p: Vec<Entity> =
        (0..=n).map(|i| a.at(a.length * i as f64 / n as f64).p).map(|p| Entity::new(Kind::Point, vec![p[0], p[1], 1.0], vec![])).collect();
    p.swap(3, 30);
    p.swap(10, 21);
    let ids = add(&w, &p);
    let r = run(&w, json!({ "do": "fit", "ids": ids, "tolerance": 0.05 })).unwrap();
    assert!(r["most"].as_f64().unwrap() < 0.05 && r["rows"].as_array().unwrap().len() == 41, "{r}");
    near(&r["pis"][1]["r"], 200.0, 0.5, "ölçüden yarıçap");

    // noktadan geçen kurp: bilinen yarıçap geri gelir
    let mid = a.at((a.curves[0].ts + a.curves[0].st) / 2.0).p;
    let mut pis = r["pis"].clone();
    pis[1]["r"] = json!(100.0);
    let road = json!({ "pis": pis, "pvis": [{"s": 0.0, "z": 0.0}, {"s": 700.0, "z": 0.0}] });
    let r = run(&w, json!({ "do": "through", "road": road, "at": 1, "q": mid })).unwrap();
    near(&r["r"], 200.0, 0.6, "noktadan geçen");
}

#[test]
fn zero_line_on_a_slope() {
    let w = Work::blank().0;
    let q = json!({ "do": "zero", "a": [0.0, 0.0], "b": [0.0, 300.0], "grade": 8.0 });
    assert_eq!(run(&w, q.clone()), Err("site_no_ground".into()));
    ground(&w, |p| p[1] * 0.2);
    w.update_terrain(&serde_json::from_value(json!({ "ground": { "kind": "points", "layer": layer(&w, "ZEMIN") } })).unwrap());
    let r = run(&w, q).unwrap();
    let l: Vec<[f64; 3]> = serde_json::from_value(r["line"].clone()).unwrap();
    assert!(l.windows(2).all(|w| (w[1][2] - w[0][2]).abs() <= 0.08 * (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]) + 1e-6));
    // 60 m kot farkı %8 ile en az 750 m ister
    assert!(r["length"].as_f64().unwrap() >= 750.0 - 1e-6);
    assert!(r["pis"].as_array().unwrap().len() > 3);
}

#[test]
fn split_join_bands_and_types() {
    let w = Work::blank().0;
    let a = axis();
    let pis = json!([{"x":0,"y":0}, {"x":400,"y":0,"r":200,"ls":0}, {"x":640,"y":320}]);
    let road = json!({ "pis": pis, "start": 100.0, "pvis": [{"s":100.0,"z":10.0,"l":0}, {"s":400.0,"z":16.0,"l":100}, {"s":100.0 + a.length,"z":12.0,"l":0}] });
    let r = run(&w, json!({ "do": "split", "road": road, "s": 200.0 })).unwrap();
    near(&r["parts"][1]["start"], 200.0, 0.0, "ikinci yolun km'si");
    let j = run(&w, json!({ "do": "join", "roads": r["parts"] })).unwrap();
    near(&j["shift"], 0.0, 0.0, "kayma");
    assert_eq!(j["road"]["pvis"].as_array().unwrap().len(), 3);
    assert_eq!(run(&w, json!({ "do": "split", "road": road, "s": 50.0 })), Err("road_split_end".into()));
    assert_eq!(run(&w, json!({ "do": "join", "roads": [road, road] })), Err("road_join_apart".into()));

    // kenarlar: ilk 200 m 3,5 m, sonra 5 m; 100–140 arasında sağ kenar çizilmemiş
    let edge = |from: f64, to: f64, off: f64| poly(&[a.at(from).aside(off), a.at(to).aside(off)], false, "KENAR");
    add(&w, &[edge(0.0, 200.0, -3.5), edge(0.0, 100.0, 3.5), edge(140.0, 200.0, 3.5), edge(200.0, 299.0, -5.0), edge(200.0, 299.0, 5.0)]);
    let short = json!({ "pis": [{"x":0,"y":0}, {"x":290,"y":0}], "start": 100.0, "pvis": [{"s":100.0,"z":10.0}, {"s":390.0,"z":10.0}] });
    let r = run(&w, json!({ "do": "types", "road": short, "layer": "KENAR", "step": 10.0, "tolerance": 0.25 })).unwrap();
    let t = r["types"].as_array().unwrap();
    assert_eq!(t.len(), 2, "{r}");
    near(&t[0]["lanes"], 3.5, 1e-9, "ilk tip");
    near(&t[1]["lanes"], 5.0, 1e-9, "ikinci tip");
    near(&t[1]["s0"], 300.0, 10.0, "değişim");
    // 110, 120, 130 emin olunmayan yerlerdir
    let unsure: Vec<f64> = r["unsure"].as_array().unwrap().iter().map(|u| u["s"].as_f64().unwrap()).collect();
    assert_eq!(unsure, [210.0, 220.0, 230.0]);
    assert_eq!(
        run(&w, json!({ "do": "types", "road": short, "layer": "YOK", "step": 10.0, "tolerance": 0.25 })),
        Err("road_no_edge".into())
    );
}

/// Düz zeminde 2 m dolgu, dolgu şevi 1,5: şev ucu platform kenarından 3 m; kamulaştırma şeridi kapalı formülle bulunur.
#[test]
fn expropriation_by_parcel() {
    let w = Work::blank().0;
    ground(&w, |_| 10.0);
    add(
        &w,
        &[
            poly(&[[0.0, 0.0], [100.0, 0.0], [100.0, 60.0], [0.0, 60.0]], true, "PARSEL"),
            poly(&[[100.0, 0.0], [300.0, 0.0], [300.0, 60.0], [100.0, 60.0]], true, "PARSEL"),
            poly(&[[0.0, 100.0], [300.0, 100.0], [300.0, 160.0], [0.0, 160.0]], true, "PARSEL"),
            write([50.0, 30.0], "101/5", "PARSEL"),
            write([200.0, 30.0], "101/6", "PARSEL"),
        ],
    );
    let road = json!({ "pis": [{"x":-50,"y":0}, {"x":350,"y":0}], "pvis": [{"s":0,"z":12.0}, {"s":400,"z":12.0}], "lanes": 3.5, "shoulder": 1.5, "crossfall": 0.0,
        "pavement": 0.0, "topsoil": 0.0, "fillSlope": 1.5, "fill_slope": 1.5 });
    let s = json!({ "ground": { "kind": "points", "layer": layer(&w, "ZEMIN") }, "road": road });
    let r = w.update_terrain(&serde_json::from_value(s).unwrap());
    assert!(r.road.unwrap().problems.is_empty());
    let r = run(&w, json!({ "do": "expropriate", "margin": 1.0, "parcels": "PARSEL", "draw": "KAMULASTIRMA" })).unwrap();
    // yarı genişlik 5 + 3 + 1 = 9 m
    near(&r["area"], 18.0 * 400.0, 1.0, "şerit");
    let p = r["parcels"].as_array().unwrap();
    assert_eq!((p.len(), &r["open"]), (2, &json!([])));
    let of = |n: &str| p.iter().find(|p| p["name"] == n).unwrap();
    near(&of("101/5")["taken"], 900.0, 0.1, "101/5");
    near(&of("101/6")["taken"], 1800.0, 0.2, "101/6");
    near(&of("101/6")["left"], 12_000.0 - 1800.0, 0.2, "kalan");
    let bands = run(&w, json!({ "do": "bands" })).unwrap();
    assert_eq!(bands.as_array().unwrap().len(), 5);
    // düz yolun su akışı uyarılır
    let water = &bands.as_array().unwrap().iter().find(|b| b["band"] == "water").unwrap()["cells"][0];
    assert_eq!(water["severity"], "warning");
}

#[test]
fn as_built_road_from_the_plan() {
    let w = Work::blank().0;
    let a = axis();
    let ids = add(&w, &drawn(&a));
    // %2 inişli yol: eksende 25 m'de bir kot, kenarlarda 5 cm alçak
    let z = |s: f64| 950.0 - 0.02 * s;
    let mut list = vec![];
    let mut s = 0.0;
    while s <= a.length {
        for (off, dz) in [(0.0, 0.0), (-4.0, -0.05), (4.0, -0.05)] {
            list.push(write(a.at(s).aside(off), &format!("{:.3}", z(s) + dz), "KOT"));
        }
        s += 25.0;
    }
    let edge = |off: f64| poly(&(0..=140).map(|i| a.at(a.length * i as f64 / 140.0).aside(off)).collect::<Vec<_>>(), false, "BORDUR");
    list.extend([edge(-4.0), edge(4.0)]);
    add(&w, &list);
    let q = json!({ "axis": ids, "edges": "BORDUR", "levels": "KOT", "step": 20.0 });
    let r = run(&w, json!({ "do": "asBuilt", "from": q })).unwrap();
    // ad ve km yazısı yok: arayüz taslak verir ve işaretler
    assert_eq!((&r["name"], &r["km"]), (&Value::Null, &Value::Null));
    let rows = r["rows"].as_array().unwrap();
    assert_eq!(rows.len(), (a.length / 20.0).floor() as usize + 2);
    near(&rows[5]["z"], z(100.0), 1e-3, "0+100");
    near(&rows[5]["edges"][0], 4.0, 0.01, "sol kenar");
    assert_eq!(rows[5]["points"].as_array().unwrap().len(), 3);
    near(&r["road"]["lanes"], 4.0, 0.051, "şerit");

    // km yazısı ve ad bulununca onlar kullanılır
    add(&w, &[write(a.at(40.0).aside(3.0), "0+140", "YAZI"), write(a.at(120.0).aside(6.0), "ATATÜRK CADDESİ", "YAZI")]);
    let r = run(&w, json!({ "do": "asBuilt", "from": q })).unwrap();
    assert_eq!((&r["name"], &r["km"]), (&json!("ATATÜRK CADDESİ"), &json!(100.0)));

    // uygulama projesi 10 cm yukarıda
    ground(&w, |_| 940.0);
    let project = json!({ "pis": r["road"]["pis"], "pvis": [{"s":0,"z":950.1}, {"s":a.length,"z": z(a.length) + 0.1}] });
    w.update_terrain(
        &serde_json::from_value(json!({ "ground": { "kind": "points", "layer": layer(&w, "ZEMIN") }, "road": project })).unwrap(),
    );
    let id = w.current_terrain().works().map(|_| 0).unwrap();
    let mut q = q;
    q["against"] = json!(id);
    let r = run(&w, json!({ "do": "asBuilt", "from": q })).unwrap();
    near(&r["rows"][3]["design"]["dz"], -0.1, 1e-3, "kot farkı");
    near(&r["rows"][3]["design"]["off"], 0.0, 1e-3, "eksen farkı");
}

/// Çizilen yolun önizlemesi: 300 m düz, R = 200 kurp, 300 m düz; boy ve kurbun ortası kapalı formülle.
#[test]
fn drawn_axis() {
    let w = Work::blank().0;
    let road = json!({ "pis": [{ "x": 0, "y": 0 }, { "x": 400, "y": 0, "r": 200, "ls": 0 }, { "x": 640, "y": 320 }], "pvis": [] });
    let r = run(&w, json!({ "do": "axis", "road": road })).unwrap();
    let a = axis();
    near(&r["length"], a.length, 1e-9, "boy");
    let turn = pegax_geom::math::atan2(320.0, 240.0);
    near(&r["length"], 800.0 - 2.0 * 200.0 * pegax_geom::math::tan(turn / 2.0) + 200.0 * turn, 1e-6, "kapalı formül");
    let c = &r["curves"][0];
    near(&c["at"], 1.0, 0.0, "some");
    near(&c["r"], 200.0, 0.0, "yarıçap");
    let mid = [c["mid"][0].as_f64().unwrap(), c["mid"][1].as_f64().unwrap()];
    let centre = [400.0 - 200.0 * pegax_geom::math::tan(turn / 2.0), 200.0];
    assert!(((mid[0] - centre[0]).powi(2) + (mid[1] - centre[1]).powi(2) - 200.0f64.powi(2)).abs() < 1e-6, "{mid:?}");
    let points = r["axis"].as_array().unwrap();
    assert_eq!(points[0], json!([0.0, 0.0]));
    near(&points.last().unwrap()[0], 640.0, 1e-6, "son");
}
