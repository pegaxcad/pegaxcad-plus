//! Altyapı modülü, kotları elle bulunan örnek çizimde (`referans/sentetik_altyapi.py`): zemin z = 100 − 0,02x − 0,005y.

use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::Path;

fn open() -> Work {
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/altyapi/sebeke.dxf")).unwrap().0;
    w.current_terrain().update(&serde_json::from_value(json!({ "ground": { "kind": "points", "layer": null } })).unwrap());
    w
}
fn run(w: &Work, job: Value) -> Result<Value, (String, String)> {
    let task: Task = serde_json::from_value(json!({ "module": "utility", "job": job })).unwrap();
    w.run(task).map_err(|e| (e.code.to_owned(), e.detail))
}
fn solve(w: &Work, net: &str, settings: Value) -> Result<Value, (String, String)> {
    run(w, json!({ "do": "solve", "net": net, "settings": { net: settings } }))
}
fn near(v: &Value, want: f64, tol: f64) {
    assert!((v.as_f64().unwrap() - want).abs() < tol, "{v} {want}");
}
fn at(x: f64, y: f64) -> [f64; 2] {
    [466_000.0 + x, 4_205_000.0 + y]
}
fn ground(x: f64, y: f64) -> f64 {
    100.0 - 0.02 * x - 0.005 * y
}
fn list<'a>(r: &'a Value, key: &str) -> &'a Vec<Value> {
    r[key].as_array().unwrap()
}
fn node(r: &Value, x: f64, y: f64) -> usize {
    let p = at(x, y);
    list(r, "nodes").iter().position(|n| (0..2).all(|i| (n["at"][i].as_f64().unwrap() - p[i]).abs() < 1e-6)).unwrap()
}
/// İki yer arasındaki boru, akış yönünde.
fn pipe(r: &Value, a: (f64, f64), b: (f64, f64)) -> Value {
    let (a, b) = (node(r, a.0, a.1), node(r, b.0, b.1));
    list(r, "pipes").iter().find(|p| p["from"] == a && p["to"] == b).unwrap_or_else(|| panic!("{a} {b}")).clone()
}
fn sewer() -> Value {
    json!({ "layer": "kanal", "names": "KANAL_NO", "population": 2000, "perHead": 100, "area": 3, "industry": 1 })
}

#[test]
fn sewer_follows_the_ground() {
    let w = open();
    let r = solve(&w, "sewer", sewer()).unwrap();
    // kol, ana hattın kenarını böler: 9 baca, 8 boru
    assert_eq!((list(&r, "nodes").len(), list(&r, "pipes").len(), r["solved"].as_bool()), (9, 8, Some(true)));
    // Ek-1: evsel 2000·100/86400 L/s, β = 19,905/2000^0,2; endüstri ×2; sızma 0,1 L/s·ha
    let total = 2000.0 * 100.0 / 86_400.0 * 19.905 / 2000f64.powf(0.2) + 2.0 + 0.3;
    near(&r["out"], total, 1e-9);
    let out = node(&r, 200.0, 60.0);
    assert!(r["nodes"][out]["outlet"] == true && r["nodes"][out]["name"] == "MEVCUT");
    assert_eq!(r["nodes"][node(&r, 0.0, 60.0)]["name"], "B1");
    // yarım daire kol: boyu 20π, birim debiyle
    let arc = 20.0 * std::f64::consts::PI;
    let unit = total / (200.0 + 60.0 + 60.0 + 50.0 + arc);
    let p = pipe(&r, (0.0, 20.0), (0.0, 60.0));
    near(&p["length"], arc, 1e-6);
    near(&p["q"], arc * unit, 1e-9);
    // birleşmeden sonraki debi, yukarıdaki boyların toplamı
    near(&pipe(&r, (120.0, 60.0), (160.0, 60.0))["q"], (arc + 60.0 + 60.0 + 60.0 + 60.0 + 40.0) * unit, 1e-9);
    // zemini 1:300'den yatık kol, 3,00 m derinden başlayıp en küçük eğimle B1'e iner; ana hat oradan örtü sınırına döner
    let up = ground(0.0, 20.0) - 3.0 - arc / 300.0;
    near(&p["down"], up, 1e-3);
    let p = pipe(&r, (0.0, 60.0), (60.0, 60.0));
    near(&p["up"], up, 1e-3);
    near(&p["slope"], (up - ground(60.0, 60.0) + 3.0) / 0.06, 1e-2);
    near(&p["down"], ground(60.0, 60.0) - 3.0, 1e-3);
    // y boyunca %0,5: kuzeyden gelen kol ters, 120,0'dan gelen düz eğimde
    near(&pipe(&r, (120.0, 0.0), (120.0, 60.0))["slope"], 5.0, 1e-2);
    let p = pipe(&r, (60.0, 120.0), (60.0, 60.0));
    near(&p["slope"], 1000.0 / 300.0, 1e-9);
    near(&p["down"], ground(60.0, 120.0) - 3.0 - 0.2, 1e-3);
    // ana hat bu yüzden 60. metrede alçalır, 2,70 örtüye %2'den yatık dönemez
    near(&pipe(&r, (60.0, 60.0), (120.0, 60.0))["up"], ground(60.0, 120.0) - 3.2, 1e-3);
    // metraj: hepsi Ø300
    assert_eq!(r["bill"]["lengths"].as_array().unwrap().len(), 1);
    near(&r["bill"]["lengths"][0][1], 370.0 + arc, 1e-6);
    // en az kazı 3,1 m derinlik × 0,9 m
    assert!(r["bill"]["cut"].as_f64().unwrap() > 3.1 * 0.9 * (370.0 + arc));
}

#[test]
fn given_values_stay() {
    let w = open();
    let mut s = sewer();
    s["spacing"] = json!(30);
    // ağız batıda: su ters akar; bir borunun çapı ve eğimi verilmiş, bir bacanın zemini ve debisi
    s["nodes"] = json!([
        { "at": at(0.0, 20.0), "outlet": true },
        { "at": at(200.0, 60.0), "ground": 110.0, "load": 7.0 }
    ]);
    s["pipes"] = json!([{ "at": at(180.0, 60.0), "d": 500, "slope": 30 }]);
    let r = solve(&w, "sewer", s.clone()).unwrap();
    assert!(list(&r, "pipes").iter().all(|p| p["length"].as_f64().unwrap() <= 30.0 + 1e-9));
    let p = list(&r, "pipes").iter().find(|p| p["from"] == node(&r, 200.0, 60.0)).unwrap();
    // ara baca 180'de: verilen yer artık bir borunun ortası değildir
    assert_eq!((p["d"].as_f64(), p["length"].as_f64().map(|l| l.round())), (Some(300.0), Some(20.0)));
    s["spacing"] = json!(0);
    let r = solve(&w, "sewer", s).unwrap();
    let p = pipe(&r, (200.0, 60.0), (160.0, 60.0));
    near(&p["d"], 500.0, 1e-9);
    near(&p["slope"], 30.0, 1e-9);
    let total = 2000.0 * 100.0 / 86_400.0 * 19.905 / 2000f64.powf(0.2) + 2.3;
    near(&p["q"], 7.0 + total * 40.0 / (370.0 + 20.0 * std::f64::consts::PI), 1e-9);
    // çap akış yönünde küçülmez
    assert_eq!(pipe(&r, (0.0, 60.0), (0.0, 20.0))["d"], 500.0);
    near(&r["nodes"][node(&r, 200.0, 60.0)]["ground"], 110.0, 1e-9);
    assert!(r["nodes"][node(&r, 200.0, 60.0)]["depth"].as_f64().unwrap() > 6.0 && p["flags"].as_array().unwrap().contains(&json!("deep")));
}

#[test]
fn storm_water_by_basins() {
    let w = open();
    let s = json!({ "layer": "YAGMUR", "rain": "5 120\n10; 85\n15 68\n", "entry": 5, "runoff": 0.5, "basins": "HAVZA", "cover": 1.2, "fill": 80 });
    let r = solve(&w, "storm", s.clone()).unwrap();
    // 0,36·0,5 + 0,36·0,5 + 0,48·0,9 = 0,792 C·ha; havzalar üç boruya bağlanır
    near(&r["source"][0], 1.2, 1e-9);
    near(&r["source"][1], 0.792 / 1.2, 1e-9);
    let first = pipe(&r, (0.0, 60.0), (60.0, 60.0));
    near(&first["q"], 0.18 * 120.0 / 0.36, 1e-9);
    assert_eq!(pipe(&r, (60.0, 120.0), (60.0, 60.0))["q"], 0.0);
    let last = pipe(&r, (120.0, 60.0), (200.0, 60.0));
    let middle = pipe(&r, (60.0, 60.0), (120.0, 60.0));
    let t = 5.0 + [&first, &middle].iter().map(|p| 60.0 / p["v"].as_f64().unwrap() / 60.0).sum::<f64>();
    near(&last["time"], t, 1e-9);
    let i = 120.0 * (t / 5.0).powf((85.0f64 / 120.0).ln() / 2f64.ln());
    near(&last["q"], 0.792 * i / 0.36, 1e-6);
    // havza katmanı yoksa alan boya göre dağılır
    let mut even = s.clone();
    even["basins"] = json!("");
    even["area"] = json!(2.6);
    near(&pipe(&solve(&w, "storm", even).unwrap(), (0.0, 60.0), (60.0, 60.0))["q"], 0.6 * 0.5 * 120.0 / 0.36, 1e-9);
    let mut bad = s;
    bad["rain"] = json!("5 120\n10 x");
    assert_eq!(solve(&w, "storm", bad), Err(("util_rain".into(), "2".into())));
}

fn water() -> Value {
    json!({
        "layer": "SU", "names": "SU_NO", "population": 4000, "perHead": 108, "peak": 2, "pressure": [20, 60],
        "nodes": [{ "at": at(-50.0, 0.0), "head": 130 }, { "at": at(210.0, 140.0), "load": 2 }],
        "pipes": [{ "at": at(205.0, 120.0), "pump": [2.5, 15] }]
    })
}
#[test]
fn water_network() {
    let w = open();
    let r = solve(&w, "water", water()).unwrap();
    // 4000·108·2/86400 = 10 L/s
    near(&r["out"], 12.0 - 10.0 * 25.0 / 830.0, 1e-9);
    let tank = node(&r, -50.0, 0.0);
    assert!(r["nodes"][tank]["name"] == "DEPO" && r["nodes"][tank]["tank"] == true);
    let (nodes, pipes) = (list(&r, "nodes"), list(&r, "pipes"));
    for (i, n) in nodes.iter().enumerate() {
        let sum = |key: &str| pipes.iter().filter(|p| p[key] == i).map(|p| p["q"].as_f64().unwrap()).sum::<f64>();
        if i != tank {
            near(&n["demand"], sum("to") - sum("from"), 1e-6);
            assert!(n["pressure"].as_f64().unwrap() >= 20.0 && n["flag"].is_null(), "{n}");
        }
        near(&n["pressure"], n["head"].as_f64().unwrap() - n["ground"].as_f64().unwrap(), 1e-9);
    }
    for p in pipes.iter().filter(|p| p["pump"] == false) {
        // Hazen–Williams
        let (q, d, l) = (p["q"].as_f64().unwrap() / 1000.0, p["d"].as_f64().unwrap() / 1000.0, p["length"].as_f64().unwrap());
        near(&p["loss"], 10.667 * l * (q / 130.0).powf(1.852) / d.powf(4.871), 1e-6);
        assert!(p["v"].as_f64().unwrap() <= 2.0);
    }
    // pompa çizim yönünde basar; 2 L/s + arkasındaki borunun payı
    let p = pipes.iter().find(|p| p["pump"] == true).unwrap();
    let q = 2.0 + 10.0 * 20.0 / 830.0;
    near(&p["q"], q, 1e-6);
    near(&p["loss"], -(4.0 / 3.0 * 15.0 - 15.0 / 3.0 * (q / 2.5).powi(2)), 1e-6);
    let mut s = water();
    s["nodes"][0]["head"] = json!(null);
    let r = solve(&w, "water", s).unwrap();
    assert_eq!((&r["solved"], &r["fault"]["code"], list(&r, "nodes").len()), (&json!(false), &json!("util_no_tank"), 9));
    let mut s = water();
    s["nodes"][0]["head"] = json!(110);
    // yük yetmeyince en büyük çapla da düşük kalan düğüm işaretlenir
    let r = solve(&w, "water", s).unwrap();
    assert!(list(&r, "nodes").iter().any(|n| n["flag"] == "low"));
}

#[test]
fn profile_drawing_and_landxml() {
    let w = open();
    let s = json!({ "sewer": sewer(), "water": water() });
    let place = json!({ "at": at(0.0, -200.0), "layer": "KESIT", "vertical": 10, "words": ["Zemin", "Akar", "Derinlik", "Uzaklık"] });
    let r = run(&w, json!({ "do": "profile", "net": "sewer", "settings": s, "from": at(59.0, 119.0), "draw": place })).unwrap();
    let names: Vec<&str> = list(&r, "nodes").iter().map(|n| n["name"].as_str().unwrap()).collect();
    assert_eq!((names.len(), names[4]), (5, "MEVCUT"));
    near(&r["length"], 200.0, 1e-6);
    // zemin her yerde düzlemdir: ilk 60 m güneye, sonra doğuya
    for g in list(&r, "ground") {
        let s = g[0].as_f64().unwrap();
        near(&g[1], if s <= 60.0 { ground(60.0, 120.0 - s) } else { ground(s, 60.0) }, 1e-3);
    }
    let on = |layer: &str| {
        let e = w.editor();
        let d = e.doc();
        d.entities.iter().filter(|x| d.name(x.layer()) == Some(layer)).count()
    };
    assert_eq!((on("KESIT_BORU"), on("KESIT_BACA"), on("KESIT_ZEMIN")), (8, 5, 1));
    run(&w, json!({ "do": "solve", "net": "sewer", "settings": s, "draw": "ATIKSU" })).unwrap();
    assert_eq!((on("ATIKSU_BORU"), on("ATIKSU_BACA"), on("ATIKSU_BORU_YAZI"), on("ATIKSU_BACA_YAZI")), (8, 9, 8, 27));
    let r = solve(&w, "sewer", sewer()).unwrap();
    let dir = std::env::temp_dir().join(format!("pegax-altyapi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (net, pipes) in [("sewer", 8), ("water", 9)] {
        let path = dir.join(format!("{net}.xml"));
        let count = run(&w, json!({ "do": "export", "net": net, "settings": s, "name": "Ağ & \"1\"", "path": path })).unwrap();
        assert_eq!(count["count"], pipes);
        let x = pegax_landxml::read(&std::fs::read(&path).unwrap()).unwrap();
        let n = &x.networks[0];
        assert_eq!((&n.name[..], n.pipes.len()), ("Ağ & \"1\"", pipes));
        if net == "sewer" {
            let k = pipe(&r, (0.0, 20.0), (0.0, 60.0));
            let p = n.pipes.iter().find(|p| p.through.is_some()).unwrap();
            assert_eq!((p.size, &p.ends[1][..]), (pegax_landxml::Size::Circle(0.3), "B1"));
            let b = n.structures.iter().find(|s| s.name == "B1").unwrap();
            near(&k["down"], b.inverts.iter().find(|v| v.0 == p.name).unwrap().1, 1e-4);
            assert!((b.p.unwrap()[2] - ground(0.0, 60.0)).abs() < 1e-3);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn without_ground() {
    let w = open();
    w.current_terrain().update(&Default::default());
    let r = solve(&w, "sewer", sewer()).unwrap();
    assert_eq!((r["solved"].as_bool(), r["missing"].as_u64(), list(&r, "nodes").len()), (Some(false), Some(9), 9));
    assert_eq!(solve(&w, "sewer", json!({ "layer": "YOK" })), Err(("cad_empty".into(), "YOK".into())));
    assert_eq!(solve(&w, "sewer", json!({ "layer": "" })).unwrap_err().0, "cad_layer");
    assert_eq!(solve(&w, "sewer", json!({ "layer": "KANAL", "sizes": "300 x" })).unwrap_err().0, "util_sizes");
    assert_eq!(solve(&w, "sewer", json!({ "layer": "KANAL", "fill": 120 })).unwrap_err().0, "invalid");
}
