//! Katmanlar ve özellikler (şartname Bölüm 8).

mod ortak;

use ortak::*;
use pegax_edit::{Changes, Editor, Fault, Track};
use pegax_model::Kind;
use serde_json::{json, Value};
use std::time::Instant;

fn on(e: &mut Editor, layer: &str, shape: Value) -> u32 {
    let r = call(e, json!({"cmd": "add", "shapes": [shape], "layer": layer})).unwrap();
    r["added"][0].as_u64().unwrap() as u32
}
fn with(mut v: Value, more: &Value) -> Value {
    v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    v
}
fn state(e: &mut Editor) -> Value {
    call(e, json!({"cmd": "state"})).unwrap()
}
fn row(e: &mut Editor, name: &str) -> Value {
    let s = state(e);
    s["layers"].as_array().unwrap().iter().find(|l| l["name"] == name && l["gone"] != true).cloned().unwrap_or(Value::Null)
}
fn style(e: &mut Editor, name: &str, style: Value) {
    call(e, with(json!({"cmd": "layer", "name": name}), &style)).unwrap();
}
fn steps(e: &Editor) -> usize {
    e.history().1
}
fn snap(e: &mut Editor, x: f64, y: f64) -> Value {
    call(e, json!({"cmd": "snap", "x": x, "y": y, "max": 1.0, "visible": [], "on": ["end"]})).unwrap()
}
/// Şimdiki fark, boş çizimde aynı hali vermeli.
fn reopened(e: &Editor) -> Editor {
    let c: Changes = serde_json::from_str(&serde_json::to_string(&e.changes()).unwrap()).unwrap();
    let mut f = new();
    assert_eq!(f.restore(&c, true), 0);
    f
}

/// T8.02: donuk katman çizime, seçime, yakalamaya girmez; çözülünce aynen döner. Kilidi olmasa da değişmez.
#[test]
fn a_frozen_layer_is_not_there() {
    let mut e = new();
    let a = on(&mut e, "A", path(&[[0.0, 0.0], [10.0, 0.0]], false));
    let b = on(&mut e, "B", path(&[[0.0, 5.0], [10.0, 5.0]], false));
    let before = e.redraw().segment_count();
    style(&mut e, "B", json!({"frozen": true}));
    assert!(e.is_stale());
    assert_eq!(e.redraw().segment_count(), before - 1);
    assert_eq!(living(&mut e), [a]);
    assert_eq!(snap(&mut e, 0.1, 5.1), Value::Null);
    assert_eq!((row(&mut e, "B")["count"].clone(), row(&mut e, "B")["frozen"].clone()), (json!(1), json!(true)));
    assert_eq!(call(&mut e, json!({"cmd": "delete", "ids": [b]})).unwrap_err(), Fault::Locked);
    assert_eq!(call(&mut e, json!({"cmd": "heirs", "ids": [a, b]})).unwrap(), json!([a]));
    // donuk katmana eklenen nesne de donuktur
    let c = on(&mut e, "B", path(&[[0.0, 9.0], [10.0, 9.0]], false));
    assert_eq!(living(&mut e), [a]);
    let mut f = reopened(&e);
    assert_eq!((living(&mut f).len(), row(&mut f, "B")["count"].clone()), (1, json!(2)));
    style(&mut e, "B", json!({"frozen": false}));
    assert_eq!(living(&mut e), [a, b, c]);
    assert!(!snap(&mut e, 0.1, 5.1).is_null());
    assert_eq!(e.redraw().segment_count(), before + 1);
    // geri alma donukluğu da geri getirir
    e.undo();
    assert_eq!(living(&mut e), [a]);
    e.undo();
    e.undo();
    assert_eq!(living(&mut e), [a, b]);
    e.redo();
    assert_eq!(living(&mut e), [a]);
}

/// Donuk nesnenin bağlı etiketi, kaynağı çözülünce yine bağlıdır.
#[test]
fn links_sleep_with_the_layer() {
    let mut e = new();
    let p = on(&mut e, "P", path(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]], true));
    let r =
        call(&mut e, json!({"cmd": "label", "ids": [p], "area": true, "height": 1, "digits": 2, "layer": "Y", "linked": true})).unwrap();
    let label = r["added"][0].as_u64().unwrap() as u32;
    style(&mut e, "P", json!({"frozen": true}));
    assert!(e.link(label).is_some_and(|l| l.source == p) && e.links().len() == 1);
    style(&mut e, "P", json!({"frozen": false}));
    call(&mut e, json!({"cmd": "vertex", "id": p, "index": 2, "to": [20, 10, 0]})).unwrap();
    let ids = living(&mut e);
    let text = ids.iter().filter_map(|i| e.entity(*i).unwrap().s.first().cloned().flatten()).next();
    assert_eq!(text.as_deref(), Some("150.00 m²"));
}

/// T8.01: bütün özellikler; hepsi tek adımda, geri alınır ve projeden aynen döner.
#[test]
fn every_property_in_one_step() {
    let mut e = new();
    on(&mut e, "A", path(&[[0.0, 0.0], [10.0, 0.0]], false));
    let n = steps(&e);
    let all = json!({"color": 0xFF0000, "lineweight": 50, "linetype": "CIT", "locked": true, "plot": false, "transparency": 40, "description": "çit"});
    let list = json!([["A", all], ["Yeni", {"color": 0x00FF00, "frozen": true}]]);
    call(&mut e, json!({"cmd": "layers", "list": list})).unwrap();
    assert_eq!(steps(&e), n + 1);
    let want = |r: &Value| {
        assert_eq!(
            (&r["lineweight"], &r["linetype"], &r["locked"], &r["plot"], &r["transparency"], &r["description"]),
            (&json!(50), &json!("CIT"), &json!(true), &json!(false), &json!(40), &json!("çit"))
        )
    };
    want(&row(&mut e, "A"));
    assert_eq!(row(&mut e, "Yeni")["frozen"], true);
    let mut f = reopened(&e);
    want(&row(&mut f, "A"));
    assert_eq!(f.changes(), e.changes());
    // çizgi saydam çizilir: %40 → 153/255
    let d = e.redraw();
    assert!(d.buckets.iter().any(|b| (b.color as u32) >> 24 == 153), "{:?}", d.buckets.iter().map(|b| b.color).collect::<Vec<_>>());
    e.undo();
    assert_eq!((row(&mut e, "A")["lineweight"].clone(), row(&mut e, "Yeni")), (json!(-3), Value::Null));
    for bad in [json!({"transparency": 91}), json!({"lineweight": 7}), json!({"linetype": "YOK"}), json!({"description": "a\nb"})] {
        assert_eq!(call(&mut e, with(json!({"cmd": "layer", "name": "A"}), &bad)).unwrap_err(), Fault::Invalid);
    }
    assert_eq!(steps(&e), n);
}

/// T8.09: birleştirilen katmanların nesneleri taşınır, katman silinir; tek adım.
#[test]
fn merging_moves_and_removes() {
    let mut e = new();
    for (l, y) in [("A", 0.0), ("B", 1.0), ("C", 2.0)] {
        on(&mut e, l, path(&[[0.0, y], [10.0, y]], false));
    }
    style(&mut e, "B", json!({"frozen": true}));
    let n = steps(&e);
    let r = call(&mut e, json!({"cmd": "mergeLayers", "names": ["A", "B"], "to": "C"})).unwrap();
    assert_eq!(r["report"], json!({"skipped": 0, "kept": 0}));
    assert_eq!((steps(&e), row(&mut e, "C")["count"].clone(), living(&mut e).len()), (n + 1, json!(3), 3));
    assert!(row(&mut e, "A").is_null() && row(&mut e, "B").is_null());
    // dosyada ve projede de yoktur
    assert!(!pegax_model::export::Model::new(e.doc()).layers.iter().any(|l| l.name == "A"));
    let mut f = reopened(&e);
    assert!(row(&mut f, "A").is_null() && row(&mut f, "C")["count"] == 3);
    e.undo();
    assert_eq!((row(&mut e, "A")["count"].clone(), row(&mut e, "B")["frozen"].clone(), living(&mut e).len()), (json!(1), json!(true), 2));
    e.redo();
    // silinmiş ada nesne çizilince katman döner
    on(&mut e, "A", path(&[[0.0, 7.0], [10.0, 7.0]], false));
    assert_eq!(row(&mut e, "A")["count"], 1);
    e.undo();
    assert!(row(&mut e, "A").is_null());
    // dolu katman silinmez
    assert_eq!(call(&mut e, json!({"cmd": "deleteLayers", "names": ["C", "0"]})).unwrap()["report"], json!({"kept": 2}));
}

/// T8.09: toplu yeniden adlandırma; adlar yer değiştirebilir, dolu ada çarpan istek hiç uygulanmaz.
#[test]
fn renaming_together() {
    let mut e = new();
    let a = on(&mut e, "A", path(&[[0.0, 0.0], [10.0, 0.0]], false));
    on(&mut e, "B", path(&[[0.0, 1.0], [10.0, 1.0]], false));
    on(&mut e, "C", path(&[[0.0, 2.0], [10.0, 2.0]], false));
    let n = steps(&e);
    call(&mut e, json!({"cmd": "renameLayers", "list": [["A", "B"], ["B", "A"]]})).unwrap();
    assert_eq!((e.entity(a).unwrap().layer.as_deref(), steps(&e)), (Some("B"), n + 1));
    assert_eq!(call(&mut e, json!({"cmd": "renameLayers", "list": [["A", "X"], ["B", "C"]]})).unwrap_err(), Fault::Taken);
    assert!(row(&mut e, "X").is_null());
    let mut f = reopened(&e);
    assert_eq!(f.entity(a).unwrap().layer.as_deref(), Some("B"));
    assert_eq!(row(&mut f, "A")["count"], 1);
    e.undo();
    assert_eq!(e.entity(a).unwrap().layer.as_deref(), Some("A"));
    // silinmiş katmanın adı boştur
    call(&mut e, json!({"cmd": "mergeLayers", "names": ["B"], "to": "C"})).unwrap();
    call(&mut e, json!({"cmd": "renameLayer", "name": "A", "to": "B"})).unwrap();
    assert_eq!((row(&mut e, "B")["count"].clone(), row(&mut e, "C")["count"].clone()), (json!(1), json!(2)));
    e.undo();
    e.undo();
    assert_eq!((row(&mut e, "A")["count"].clone(), row(&mut e, "B")["count"].clone()), (json!(1), json!(1)));
}

/// T8.14, T8.15, T8.25: ortak ve çeşitli değerler; değişiklik hepsine ve tek adımda.
#[test]
fn shared_and_varied_properties() {
    let mut e = new();
    let a = on(&mut e, "A", path(&[[0.0, 0.0], [10.0, 0.0]], false));
    let b = on(&mut e, "B", path(&[[0.0, 1.0], [10.0, 1.0]], false));
    let n = steps(&e);
    let set = |e: &mut Editor, ids: Value, p: Value| call(e, with(json!({"cmd": "props", "ids": ids}), &p)).map(|r| r["added"].clone());
    let r = set(&mut e, json!([a]), json!({"linetype": "CENTER", "lineweight": 30, "transparency": 20})).unwrap();
    let info = call(&mut e, json!({"cmd": "info", "ids": [r[0], b]})).unwrap();
    for k in ["layer", "linetype", "lineweight", "transparency"] {
        assert!(info[k].is_null(), "{k}: {}", info[k]);
    }
    assert_eq!(
        (&info["color"], &info["linetypeScale"], &info["vertices"], &info["levels"]),
        (&json!(256), &json!(1.0), &json!(4), &json!([0.0, 0.0]))
    );
    let r =
        set(&mut e, json!([r[0], b]), json!({"linetype": "ByBlock", "lineweight": -2, "transparency": -2, "linetypeScale": 2.5})).unwrap();
    assert_eq!(steps(&e), n + 2);
    let info = call(&mut e, json!({"cmd": "info", "ids": r})).unwrap();
    assert_eq!(
        (&info["linetype"], &info["lineweight"], &info["transparency"], &info["linetypeScale"]),
        (&json!("ByBlock"), &json!(-2), &json!(-2), &json!(2.5))
    );
    let r = set(&mut e, r, json!({"linetype": "ByLayer", "lineweight": -1, "transparency": -1})).unwrap();
    assert!(e.entity(r[0].as_u64().unwrap() as u32).unwrap().linetype.is_none());
    for bad in [json!({"linetype": "YOK"}), json!({"lineweight": 7}), json!({"transparency": 95}), json!({"data": [["a=b", "x"]]})] {
        assert_eq!(set(&mut e, r.clone(), bad).unwrap_err(), Fault::Invalid);
    }
}

/// T8.16: bütün tipler yüklemeden kullanılır; çitin yazısı ekranda; genel ölçek deseni büyütür.
#[test]
fn line_types_need_no_loading() {
    let mut e = new();
    let id = on(&mut e, "A", path(&[[0.0, 0.0], [200.0, 0.0]], false));
    let mut id = json!(id);
    for l in pegax_edit::linetypes::LINETYPES.iter() {
        id = call(&mut e, json!({"cmd": "props", "ids": [id], "linetype": l.name})).unwrap()["added"][0].clone();
        let d = e.redraw();
        assert!(d.segment_count() > 1, "{}", l.name);
        assert_eq!(d.texts.iter().any(|t| t.text == "x"), l.name == "CIT", "{}", l.name);
    }
    call(&mut e, json!({"cmd": "props", "ids": [id], "linetype": "DASHED"})).unwrap();
    // 200 / 15: 14 çizgi; iki kat ölçekte 200 / 30: 7
    assert_eq!(e.redraw().segment_count(), 14);
    call(&mut e, json!({"cmd": "linetypeScale", "value": 2})).unwrap();
    assert!(e.is_stale());
    assert_eq!(e.redraw().segment_count(), 7);
    assert_eq!(reopened(&e).doc().linetype_scale, 2.0);
    e.undo();
    assert_eq!((e.redraw().segment_count(), e.doc().linetype_scale), (14, 1.0));
    assert_eq!(call(&mut e, json!({"cmd": "linetypeScale", "value": 0})).unwrap_err(), Fault::Invalid);
}

/// T8.18: eğim, kot aralığı, köşe sayısı.
#[test]
fn engineering_values() {
    let mut e = new();
    let a = on(&mut e, "A", json!({"kind": "path", "closed": false, "points": [[0, 0, 100, 0], [30, 40, 103, 0], [30, 90, 104, 0]]}));
    let i = info(&mut e, a);
    assert_eq!((&i["vertices"], &i["levels"], &i["length"]), (&json!(3), &json!([100.0, 104.0]), &json!(100.0)));
    assert!(near(i["slope"].as_f64().unwrap(), 4.0));
}

/// Ayakkabı bağı formülü, çözümden bağımsız: ilk köşeye göre.
fn shoelace(e: &Editor, id: u32) -> f64 {
    let x = e.entity(id).unwrap();
    let v: Vec<[f64; 2]> = match x.kind {
        Kind::LwPolyline => x.f[1..].chunks(3).map(|p| [p[0], p[1]]).collect(),
        _ => x.f.chunks(4).map(|p| [p[0], p[1]]).collect(),
    };
    let o = v[0];
    let n = v.len();
    let cross = |a: [f64; 2], b: [f64; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (b[0] - o[0]) * (a[1] - o[1]);
    ((0..n).map(|k| cross(v[k], v[(k + 1) % n])).sum::<f64>() / 2.0).abs()
}

/// T8.19, T8.24: ters alan 1e-6 m² içinde; ülke koordinatında, iki yönlü, büyüterek ve küçülterek.
#[test]
fn an_edge_moves_to_the_wanted_area() {
    let o = [434_000.0, 4_188_000.0];
    let ring = [[0.0, 0.0], [52.3, -4.1], [61.7, 33.9], [40.2, 48.8], [-7.6, 38.4]].map(|p: [f64; 2]| [p[0] + o[0], p[1] + o[1]]);
    let mut back = ring;
    back.reverse();
    let mut tried = 0;
    for ring in [ring, back] {
        let mut e = new();
        let id = on(&mut e, "P", path(&ring, true));
        let area = shoelace(&e, id);
        let was = e.entity(id).unwrap();
        for k in 0..5 {
            for want in [area * 0.8, area + 0.01, area * 1.1, 2000.0] {
                let r = match call(&mut e, json!({"cmd": "edgeArea", "id": id, "index": k, "area": want})) {
                    Ok(r) => r,
                    Err(f) => {
                        assert_eq!(f, Fault::TooLarge);
                        continue;
                    }
                };
                tried += 1;
                let made = r["added"][0].as_u64().unwrap() as u32;
                assert!((shoelace(&e, made) - want).abs() < 1e-6, "{k} {want} {}", shoelace(&e, made));
                // yalnız iki köşe oynar; kenarın doğrultusu ve komşularınki değişmez
                let t = Track::of(&e.entity(made).unwrap()).unwrap();
                let u = Track::of(&was).unwrap();
                for (a, b) in t.els.iter().zip(&u.els) {
                    let d = |e: &pegax_edit::prims::El| {
                        let (p, q) = (e.at(0.0), e.at(1.0));
                        let l = (q[0] - p[0]).hypot(q[1] - p[1]);
                        [(q[0] - p[0]) / l, (q[1] - p[1]) / l]
                    };
                    assert!((d(a)[0] - d(b)[0]).abs() < 1e-8 && (d(a)[1] - d(b)[1]).abs() < 1e-8);
                }
                e.undo();
            }
        }
    }
    assert!(tried >= 24, "{tried}");
    let mut e = new();
    // dikdörtgenin kenarı: 10 × 20'den 300'e, kapalı formülle 5 m
    let id = on(&mut e, "P", path(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [0.0, 10.0]], true));
    let made = run(&mut e, json!({"cmd": "edgeArea", "id": id, "index": 2, "area": 300})).unwrap()[0];
    assert_eq!(e.entity(made).unwrap().f, [0.0, 0.0, 0.0, 0.0, 20.0, 0.0, 0.0, 20.0, 15.0, 0.0, 0.0, 15.0, 0.0]);
    let open = on(&mut e, "P", path(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0]], false));
    assert_eq!(call(&mut e, json!({"cmd": "edgeArea", "id": open, "index": 0, "area": 300})).unwrap_err(), Fault::Unsupported);
    // üçgenin kenarı tepeyi aşamaz: alan sıfıra yaklaşır, geçmez
    let t = on(&mut e, "P", path(&[[0.0, 0.0], [10.0, 0.0], [5.0, 10.0]], true));
    let r = call(&mut e, json!({"cmd": "edgeArea", "id": t, "index": 0, "area": 0.5})).unwrap();
    assert!((shoelace(&e, r["added"][0].as_u64().unwrap() as u32) - 0.5).abs() < 1e-9);
}

/// T8.21: ek veri sorguda, etikette ve panelde; kaynağın verisi değişince etiket de değişir.
#[test]
fn data_in_queries_and_labels() {
    let mut e = new();
    let sq = |x: f64| path(&[[x, 0.0], [x + 10.0, 0.0], [x + 10.0, 10.0], [x, 10.0]], true);
    let ids: Vec<u32> = (0..3).map(|k| on(&mut e, "P", sq(20.0 * k as f64))).collect();
    let data = |e: &mut Editor, id: Value, d: Value| call(e, json!({"cmd": "props", "ids": [id], "data": d})).unwrap()["added"][0].clone();
    let a = data(&mut e, json!(ids[0]), json!([["Malik", "Ali Işık"], ["hisse", "3"]]));
    let b = data(&mut e, json!(ids[1]), json!([["Malik", "Ayşe Öz"], ["hisse", "12"]]));
    let mut ask =
        |q: &str| call(&mut e, json!({"cmd": "ask", "text": q, "visible": [], "selection": [], "fence": null})).unwrap()["ids"].clone();
    assert_eq!(ask("veri.malik = \"ali*\""), json!([a]));
    assert_eq!(ask("[MALİK] içerir öz ve [hisse] > 5"), json!([b]));
    assert_eq!(ask("[malik] ≠ \"ali*\""), json!([b]));
    assert_eq!(ask("tür = poligon ve [hisse] <= 12"), json!([a, b]));
    let info = call(&mut e, json!({"cmd": "info", "ids": [a, b]})).unwrap();
    assert_eq!(info["data"], json!([["Malik", null], ["hisse", null]]));
    let r = call(
        &mut e,
        json!({"cmd": "label", "ids": [a], "area": true, "height": 1, "digits": 1, "linked": true, "form": "{malik} · {alan} m²"}),
    )
    .unwrap();
    let texts = |e: &Editor| -> Vec<String> { e.links().keys().filter_map(|i| e.entity(*i).unwrap().s[0].clone()).collect() };
    assert_eq!((r["linked"].clone(), texts(&e)), (json!(1), vec!["Ali Işık · 100.0 m²".to_string()]));
    let a = data(&mut e, a, json!([["malik", "Can"], ["hisse", ""]]));
    assert_eq!(texts(&e), ["Can · 100.0 m²"]);
    assert_eq!(e.entity(a.as_u64().unwrap() as u32).unwrap().data, [("Malik".to_string(), "Can".to_string())]);
    let f = reopened(&e);
    assert_eq!(texts(&f), ["Can · 100.0 m²"]);
}

/// T8.22, T8.23: 10 000 katmanın dökümü; donuk katmanın çizim ve yakalama süresine katkısı.
#[test]
fn many_layers_and_frozen_speed() {
    let mut e = new();
    let list: Vec<Value> = (0..10_000).map(|k| json!([format!("K{k:05}"), {"color": k}])).collect();
    let t = Instant::now();
    call(&mut e, json!({"cmd": "layers", "list": list})).unwrap();
    let state = state(&mut e).to_string();
    println!("10 000 katman: ekleme ve döküm {:?}, {} KB", t.elapsed(), state.len() / 1024);
    let shapes = |y0: f64, n: usize| -> Vec<Value> {
        (0..n).map(|k| path(&[[(k % 300) as f64, y0 + (k / 300) as f64], [(k % 300) as f64 + 0.7, y0 + (k / 300) as f64]], false)).collect()
    };
    call(&mut e, json!({"cmd": "add", "shapes": shapes(0.0, 1000), "layer": "AZ"})).unwrap();
    let time = |e: &mut Editor| {
        let t = Instant::now();
        (0..5).for_each(|_| assert!(e.redraw().segment_count() > 0));
        let draw = t.elapsed().as_secs_f64() / 5.0;
        snap(e, 5.0, 1.0);
        let t = Instant::now();
        (0..200).for_each(|_| assert!(!snap(e, 5.0, 1.0).is_null()));
        (draw, t.elapsed().as_secs_f64() / 200.0)
    };
    let alone = time(&mut e);
    call(&mut e, json!({"cmd": "add", "shapes": shapes(0.1, 100_000), "layer": "COK"})).unwrap();
    let full = time(&mut e);
    style(&mut e, "COK", json!({"frozen": true}));
    let frozen = time(&mut e);
    println!("çizim ve yakalama (ms): yalnız {alone:.6?}, dolu {full:.6?}, donuk {frozen:.6?}");
    assert_eq!(e.redraw().segment_count(), 1000);
    // donuk nesnenin yalnız bayrağına bakılır
    assert!(frozen.0 - alone.0 < (full.0 - alone.0) / 2.0, "{frozen:?} {full:?}");
}
