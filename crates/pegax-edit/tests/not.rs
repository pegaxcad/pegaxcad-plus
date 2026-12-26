//! Yazı, ölçü, etiket ve bloklar (şartname Bölüm 9 ve 10). Beklenen değerler elle ya da kapalı formülledir; her `run`, önizlemenin
//! uygulanan geometriyle aynı olduğunu ve iz bırakmadığını da denetler.

mod ortak;

use ortak::*;
use pegax_edit::{Editor, Fault, Outside, Tables};
use pegax_model::Kind;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

fn note(e: &mut Editor, job: Value) -> Result<Vec<u32>, Fault> {
    run(e, json!({"cmd": "note", "job": job}))
}
fn ask(e: &mut Editor, job: Value) -> Value {
    let r = call(e, json!({"cmd": "note", "job": job})).unwrap();
    // değiştiren işin raporu durumun içindedir
    if r.get("revision").is_some() {
        r["report"].clone()
    } else {
        r
    }
}
/// Çizimdeki bütün yazılar: ekranda görünenler, sırasız.
fn texts(e: &Editor) -> Vec<String> {
    let doc = e.doc();
    let ids = (0..doc.entities.len()).filter(|i| !doc.entities.get(*i).is_deleted());
    let d = pegax_model::tessellate_some(doc, Default::default(), ids, None);
    let mut v: Vec<String> = d.texts.iter().map(|t| t.text.to_string()).collect();
    v.sort();
    v
}
fn square(e: &mut Editor, x: f64, y: f64, w: f64) -> u32 {
    add(e, path(&[[x, y], [x + w, y], [x + w, y + w], [x, y + w]], true))
}
fn drag(e: &mut Editor, id: u32, k: usize, to: P2) -> Vec<u32> {
    run(e, json!({"cmd": "grip", "items": [{"id": id, "kind": "vertex", "index": k}], "to": to})).unwrap()
}
fn all_notes(e: &Editor) -> Vec<u32> {
    e.notes().keys().copied().collect()
}
/// Geri alıp yineler: yazılar ve bağlar aynı kalır.
fn there_and_back(e: &mut Editor) {
    let now = (texts(e), format!("{:?}", e.notes()));
    let mut n = 0;
    while e.undo() {
        n += 1;
    }
    for _ in 0..n {
        assert!(e.redo());
    }
    assert_eq!((texts(e), format!("{:?}", e.notes())), now);
}
fn styles(e: &mut Editor, f: impl FnOnce(&mut Tables)) {
    let mut t = e.tables().clone();
    f(&mut t);
    note(e, json!({"op": "setTables", "tables": t})).unwrap();
}

/// T10.15, T10.16: gösterilen nesneye göre tür ve değer.
#[test]
fn smart_and_typed_dimensions() {
    let mut e = new();
    let a = add(&mut e, path(&[[0.0, 0.0], [30.0, 40.0]], false));
    let c = add(&mut e, json!({"kind": "circle", "c": [100, 0], "r": 7.5}));
    let arc = add(&mut e, json!({"kind": "sector", "c": [200, 0], "r": 10, "start": 0, "sweep": 90}));
    let b = add(&mut e, path(&[[0.0, 0.0], [50.0, 0.0]], false));
    let p = add(&mut e, path(&[[0.0, 60.0], [50.0, 60.0]], false));
    let mut value = |kind: &str, picks: Value, place: P2| {
        let made = note(&mut e, json!({"op": "dim", "kind": kind, "picks": picks, "place": place})).unwrap();
        let shape = format!("{:?}", e.note(made[0]).unwrap().shape);
        let v = ask(&mut e, json!({"op": "of", "id": made[0]}))["value"].as_f64().unwrap();
        e.undo();
        (shape.split([' ', '(']).next().unwrap().to_owned(), (v * 1e9).round() / 1e9)
    };
    let on = |p: P2, id: u32| json!([{"p": p, "id": id}]);
    let is = |s: &str, v: f64| (s.to_owned(), v);
    // çizgi: üstte yatay, yanda dikey, kendi kutusunda hizalı
    assert_eq!(value("auto", on([15.0, 20.0], a), [15.0, 60.0]), is("Linear", 30.0));
    assert_eq!(value("auto", on([15.0, 20.0], a), [50.0, 20.0]), is("Linear", 40.0));
    assert_eq!(value("auto", on([15.0, 20.0], a), [20.0, 18.0]), is("Aligned", 50.0));
    assert_eq!(value("auto", on([107.5, 0.0], c), [120.0, 5.0]), is("Diameter", 15.0));
    assert_eq!(value("auto", on([200.0 + 50f64.sqrt(), 50f64.sqrt()], arc), [220.0, 5.0]), is("Radius", 10.0));
    let two = |p: P2, q: P2, x: u32, y: u32| json!([{"p": p, "id": x}, {"p": q, "id": y}]);
    // tan⁻¹(4/3)
    assert_eq!(value("auto", two([15.0, 20.0], [25.0, 0.0], a, b), [20.0, 5.0]), is("Angle", 53.130102354));
    // koşut doğrular arasında uzaklık
    assert_eq!(value("auto", two([25.0, 0.0], [25.0, 60.0], b, p), [60.0, 30.0]), is("Linear", 60.0));
    assert_eq!(value("arcLength", on([200.0 + 50f64.sqrt(), 50f64.sqrt()], arc), [220.0, 5.0]), is("ArcLength", 15.707963268));
    let free = |v: &[P2]| json!(v.iter().map(|p| json!({"p": p})).collect::<Vec<_>>());
    assert_eq!(value("ordinate", free(&[[12.5, 7.0]]), [12.5, 30.0]), is("Ordinate", 12.5));
    assert_eq!(value("ordinate", free(&[[12.5, 7.0]]), [30.0, 7.0]), is("Ordinate", 7.0));
    assert_eq!(value("angle", free(&[[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]]), [5.0, 5.0]), is("Angle", 90.0));
    let r = note(&mut e, json!({"op": "dim", "kind": "rotated", "angle": 45, "picks": [{"p": [0, 0]}, {"p": [10, 0]}], "place": [0, 9]}))
        .unwrap();
    assert!((ask(&mut e, json!({"op": "of", "id": r[0]}))["value"].as_f64().unwrap() - 50f64.sqrt()).abs() < 1e-9);
}

/// T10.16: zincir öncekinin bittiği yerden, taban çizgisi aynı baştan ve bir satır dışarıdan.
#[test]
fn chain_and_baseline() {
    let mut e = new();
    let d = note(&mut e, json!({"op": "dim", "kind": "horizontal", "picks": [{"p": [0, 0]}, {"p": [10, 0]}], "place": [5, 5]})).unwrap()[0];
    let c = note(&mut e, json!({"op": "dim", "kind": "chain", "base": d, "picks": [{"p": [25, 3]}], "place": [0, 0]})).unwrap()[0];
    let n = e.note(c).unwrap().clone();
    assert_eq!((n.points[0], n.points[1], n.points[2][1]), ([10.0, 0.0], [25.0, 3.0], 5.0));
    let b = note(&mut e, json!({"op": "dim", "kind": "baseline", "base": d, "picks": [{"p": [25, 3]}], "place": [0, 0]})).unwrap()[0];
    let n = e.note(b).unwrap().clone();
    assert!(n.points[0] == [0.0, 0.0] && n.points[2][1] > 5.0);
    assert_eq!(texts(&e), ["10.00", "15.00", "25.00"]);
}

/// T10.17: stil değişince onu kullanan ölçüler aynı adımda değişir, tek geri almayla döner.
#[test]
fn dimension_style_drives_all() {
    let mut e = new();
    styles(&mut e, |t| {
        t.dims = serde_json::from_value(json!([{"name": "A", "scale": 500}, {"name": "B"}])).unwrap();
    });
    for (s, y) in [("A", 0.0), ("B", 50.0)] {
        note(
            &mut e,
            json!({"op": "dim", "kind": "aligned", "style": s, "picks": [{"p": [0, y]}, {"p": [12.3456, y]}], "place": [5, y + 5.0]}),
        )
        .unwrap();
    }
    assert_eq!(texts(&e), ["12.35", "12.35"]);
    let before = e.revision();
    styles(&mut e, |t| {
        (t.dims[0].digits, t.dims[0].suffix, t.dims[0].tolerance) = (3, true, Some([0.01, 0.01]));
    });
    assert_eq!(texts(&e), ["12.346 ±0.010 m", "12.35"]);
    assert!(e.undo() && e.revision() == before);
    assert_eq!((texts(&e), e.tables().dims[0].digits), (vec!["12.35".to_owned(), "12.35".into()], 2));
    assert!(e.redo());
    there_and_back(&mut e);
    // geçersiz ve aynı adlı stil alınmaz
    let mut t = e.tables().clone();
    t.dims[1].name = "a".into();
    assert!(note(&mut e, json!({"op": "setTables", "tables": t})).is_err());
}

/// T10.18: kaynak değişince değer ve konum, kopunca işaret; yeniden bağlanır.
#[test]
fn associative_dimension() {
    let mut e = new();
    let s = square(&mut e, 0.0, 0.0, 10.0);
    note(&mut e, json!({"op": "dim", "kind": "auto", "picks": [{"p": [5, 0], "id": s}], "place": [5, -4]})).unwrap();
    assert_eq!(texts(&e), ["10.00"]);
    let s = drag(&mut e, s, 1, [14.0, 0.0])[0];
    assert_eq!(texts(&e), ["14.00"]);
    // bütünüyle taşınınca ölçü çizgisi de gider
    let m = run(&mut e, json!({"cmd": "move", "ids": [s], "d": [100, 50], "copy": false})).unwrap();
    let id = all_notes(&e)[0];
    let n = e.note(id).unwrap().clone();
    assert_eq!((n.points[0], n.points[1], n.points[2][1]), ([100.0, 50.0], [114.0, 50.0], 46.0));
    // birlikte kopyalanan ölçü kopyaya bağlıdır
    let s = m.iter().copied().find(|i| e.doc().entities.get(*i as usize).kind() != Kind::Insert).unwrap();
    let c = run(&mut e, json!({"cmd": "move", "ids": [s, id], "d": [0, 100], "copy": true})).unwrap();
    let copy = c.iter().copied().find(|i| e.note(*i).is_none()).unwrap();
    drag(&mut e, copy, 1, [121.0, 150.0]);
    assert_eq!(texts(&e), ["14.00", "21.00"]);
    run(&mut e, json!({"cmd": "delete", "ids": [s]})).unwrap();
    let broken = ask(&mut e, json!({"op": "broken"}));
    assert_eq!((broken.as_array().unwrap().len(), texts(&e).len()), (1, 2));
    // yerine çizilen kenara yeniden bağlanır
    let t = add(&mut e, path(&[[100.0, 50.0], [114.0, 50.0]], false));
    let ids = json!([broken[0]["id"]]);
    note(&mut e, json!({"op": "reconnect", "ids": ids})).unwrap();
    assert_eq!(ask(&mut e, json!({"op": "broken"})), json!([]));
    drag(&mut e, t, 1, [109.0, 50.0]);
    assert_eq!(texts(&e), ["21.00", "9.00"]);
    there_and_back(&mut e);
}

/// T10.19: parselin bütün kenarları dışarıdan ölçülür; semt, eğim ve kot farkı etiketle yazılır.
#[test]
fn edge_dimensions_and_bearing() {
    let mut e = new();
    let s = square(&mut e, 1000.0, 2000.0, 20.0);
    let d = note(&mut e, json!({"op": "dimEdges", "ids": [s], "distance": 3, "style": ""})).unwrap();
    assert_eq!((d.len(), texts(&e)), (4, vec!["20.00".to_owned(); 4]));
    let line = |n: &pegax_edit::Note| n.points[2];
    let list: Vec<P2> = e.notes().values().map(|n| line(n)).collect();
    assert_eq!(list, [[1010.0, 1997.0], [1023.0, 2010.0], [1010.0, 2023.0], [997.0, 2010.0]]);
    let mut e = new();
    // kuzeydoğuya 45°: semt 50 grad; 100 m'de 5 m yükselir
    let k = 100.0 / 2f64.sqrt();
    let l = add(&mut e, json!({"kind": "path", "closed": false, "points": [[0, 0, 100, 0], [k, k, 105, 0]]}));
    styles(&mut e, |t| {
        t.labels = serde_json::from_value(json!([
            {"name": "Semt", "target": "edges", "form": "{semt:4} / {uzunluk:2}", "height": 2},
            {"name": "Eğim", "target": "line", "form": "%{egim:1} Δ{kotfarki:2}", "height": 2}
        ]))
        .unwrap();
    });
    note(&mut e, json!({"op": "labelAll", "style": "Semt", "ids": [l]})).unwrap();
    note(&mut e, json!({"op": "labelAll", "style": "Eğim", "ids": [l]})).unwrap();
    assert_eq!(texts(&e), ["%5.0 Δ5.00", "50.0000 / 100.00"]);
}

/// T10.20 (çizim tarafı): stil "arazide" ise dışarıdan gelen katsayı uygulanır.
#[test]
fn ground_length_uses_the_given_factor() {
    let mut e = new();
    e.refresh(Outside { ground: Some(Arc::new(|_, _, z| Some(1.0 + z.unwrap_or(0.0) / 1e6))), ..Default::default() });
    styles(&mut e, |t| t.dims = serde_json::from_value(json!([{"name": "Arazi", "ground": true, "digits": 3}])).unwrap());
    add(&mut e, json!({"kind": "path", "closed": false, "points": [[0, 0, 1000, 0], [1000, 0, 1000, 0]]}));
    note(&mut e, json!({"op": "dim", "kind": "aligned", "picks": [{"p": [0, 0]}, {"p": [1000, 0]}], "place": [500, 10]})).unwrap();
    assert_eq!(texts(&e), ["1001.000"]);
}

/// T10.09: işaret çizgisi; kol eklenir, silinir; ok ucu nesneyle gider, yazı yerinde kalır.
#[test]
fn leader_legs() {
    let mut e = new();
    let p = square(&mut e, 0.0, 0.0, 10.0);
    let id = note(&mut e, json!({"op": "leader", "points": [[30, 30], [10, 10]], "text": "Köşe taşı", "style": ""})).unwrap()[0];
    let id = note(&mut e, json!({"op": "leg", "id": id, "to": [10, 0]})).unwrap()[0];
    assert_eq!(e.note(id).unwrap().points.len(), 3);
    drag(&mut e, p, 2, [12.0, 15.0]);
    let id = all_notes(&e)[0];
    let n = e.note(id).unwrap();
    assert_eq!((n.points[1], n.points[2]), ([12.0, 15.0], [10.0, 0.0]));
    let id = note(&mut e, json!({"op": "leg", "id": id, "to": [0, 0], "remove": 1})).unwrap()[0];
    assert_eq!(e.note(id).unwrap().points.len(), 2);
    assert!(note(&mut e, json!({"op": "leg", "id": id, "to": [0, 0], "remove": 1})).is_err());
    assert_eq!(texts(&e), ["Köşe taşı"]);
    there_and_back(&mut e);
}

/// T10.07, T10.08: formüllü tablo ve kaynağı değişince yenilenen koordinat tablosu.
#[test]
fn tables_compute_and_follow() {
    let mut e = new();
    let cells = json!([["Kalem", "Miktar"], ["A", "12.5"], ["B", "7.5"], ["Toplam", "=SUM(B2:B3)"]]);
    let t = note(&mut e, json!({"op": "table", "p": [0, 0], "cells": cells, "height": 2})).unwrap()[0];
    assert!(texts(&e).contains(&"20.0".to_owned()), "{:?}", texts(&e));
    let shape = serde_json::to_value(&e.note(t).unwrap().shape).unwrap();
    let mut shape = shape;
    shape["cells"][1][1] = json!("22.5");
    note(&mut e, json!({"op": "edit", "id": t, "shape": shape})).unwrap();
    assert!(texts(&e).iter().any(|t| t.starts_with("30")), "{:?}", texts(&e));
    let mut e = new();
    let p = square(&mut e, 0.0, 0.0, 10.0);
    note(&mut e, json!({"op": "table", "p": [50, 50], "cells": [], "height": 2, "data": {"of": "corners"}, "uses": [p]})).unwrap();
    assert!(texts(&e).contains(&"10.000".to_owned()));
    drag(&mut e, p, 2, [17.25, 10.0]);
    assert!(texts(&e).contains(&"17.250".to_owned()));
    there_and_back(&mut e);
}

/// T10.04: alanlar; dış değer değişince adım açılmadan yenilenir.
#[test]
fn fields_follow_the_outside() {
    let mut e = new();
    let out = |d: &str| Outside {
        fields: BTreeMap::from([("tarih".into(), d.into()), ("proje_adi".into(), "Deneme".into())]),
        ..Default::default()
    };
    e.refresh(out("01.02.2030"));
    let line =
        |s: &str| json!({"op": "line", "p": [0, 0], "height": 2, "rot": 0, "text": s, "align": [0, 0], "style": null, "layer": null});
    note(&mut e, line("{PROJE_ADI} – {TARIH}")).unwrap();
    assert_eq!(texts(&e), ["Deneme – 01.02.2030"]);
    e.refresh(out("03.04.2031"));
    assert_eq!(texts(&e), ["Deneme – 03.04.2031"]);
    assert!(e.undo() && texts(&e).is_empty());
    // alan, parselin alanı
    let s = square(&mut e, 0.0, 0.0, 10.0);
    note(&mut e, line("Alan {ALAN:1} m²")).unwrap();
    assert_eq!(texts(&e), ["Alan 100.0 m²"]);
    drag(&mut e, s, 2, [10.0, 20.0]);
    assert_eq!(texts(&e), ["Alan 150.0 m²"]);
}

/// T10.01, T10.02: tek satır hizalanır; çok satırlı yazı biçim kodlarıyla saklanır ve düzenlenir.
#[test]
fn single_and_multi_line() {
    let mut e = new();
    let id = note(
        &mut e,
        json!({"op": "line", "p": [5, 5], "height": 2, "rot": 30, "text": "ORTA", "align": [1, 2], "style": null, "layer": "Y"}),
    );
    let t = e.entity(id.unwrap()[0]).unwrap();
    assert_eq!((t.kind, t.i[0], t.i[1], t.f[4], t.layer.as_deref()), (Kind::Text, 1, 2, 30.0, Some("Y")));
    let raw = "{\\fArial|b1;Kalın} ve {\\C1;kırmızı}\nm² ± ø";
    let para = |text: &str, id: Value| json!({"op": "para", "p": [0, 0], "text": text, "height": 2, "width": 60, "attach": 1, "columns": [2, 4], "id": id});
    let id = note(&mut e, para(raw, Value::Null)).unwrap()[0];
    let got = ask(&mut e, json!({"op": "of", "id": id}));
    assert_eq!(
        (got["para"]["raw"].as_str().unwrap(), got["para"]["columns"].clone()),
        ("{\\fArial|b1;Kalın} ve {\\C1;kırmızı}\\Pm² ± ø", json!([2.0, 4.0]))
    );
    let id = note(&mut e, para("yeni", json!(id))).unwrap()[0];
    assert_eq!(e.entity(id).unwrap().s[0].as_deref(), Some("yeni"));
    assert!(note(&mut e, para("  ", Value::Null)).is_err());
}

/// T10.03: sabit yükseklik yazılana ağır basar; stil değişince yazılar aynı adımda yenilenir, elle verilen boy stil değişmedikçe kalır.
#[test]
fn text_style_drives_all() {
    let mut e = new();
    let style = |height: f64| pegax_model::TextStyle { name: "BASLIK".into(), height, width: 0.8, ..Default::default() };
    styles(&mut e, |t| t.texts = vec![style(3.0)]);
    let line = |style: Value| json!({"op": "line", "p": [5, 5], "height": 1, "rot": 0, "text": "PAFTA", "align": [0, 0], "style": style, "layer": "Y"});
    let a = note(&mut e, line(json!("BASLIK"))).unwrap()[0];
    let b = note(&mut e, line(Value::Null)).unwrap()[0];
    assert_eq!((e.entity(a).unwrap().f[3], e.entity(a).unwrap().f[5], e.entity(b).unwrap().f[3]), (3.0, 0.8, 1.0));
    let steps = e.history().0.len();
    styles(&mut e, |t| t.texts = vec![style(4.0)]);
    assert_eq!(e.history().0.len(), steps + 1);
    let heights = |e: &Editor| {
        let mut h: Vec<f64> =
            (0..e.doc().entities.len() as u32).filter_map(|i| e.entity(i).ok()).filter(|x| x.kind == Kind::Text).map(|x| x.f[3]).collect();
        h.sort_by(f64::total_cmp);
        h
    };
    assert_eq!(heights(&e), [1.0, 4.0]);
    e.undo();
    assert_eq!((heights(&e), e.tables().texts[0].height), (vec![1.0, 3.0], 3.0));
}

/// T10.05: bütün yazılarda bulur; bağlı etiketi değiştirmez; biçim kodu yazı değildir.
#[test]
fn find_and_replace() {
    let mut e = new();
    let line =
        |s: &str| json!({"op": "line", "p": [0, 0], "height": 2, "rot": 0, "text": s, "align": [0, 0], "style": null, "layer": null});
    note(&mut e, line("Arsa ARSA arsalı")).unwrap();
    note(&mut e, json!({"op": "para", "p": [0, 0], "text": "{\\fArsa;arsa}", "height": 2, "width": 0, "attach": 1})).unwrap();
    note(&mut e, json!({"op": "leader", "points": [[30, 30], [10, 10]], "text": "arsa payı", "style": ""})).unwrap();
    note(&mut e, json!({"op": "table", "p": [50, 50], "cells": [["arsa", "1"]], "height": 2})).unwrap();
    let search = |w: bool| json!({"find": "arsa", "word": w});
    let hits = ask(&mut e, json!({"op": "find", "search": search(false)}));
    assert_eq!(hits.as_array().unwrap().iter().map(|h| h["count"].as_u64().unwrap()).collect::<Vec<_>>(), [3, 1, 1, 1]);
    let before = e.revision();
    let r = ask(&mut e, json!({"op": "replace", "search": search(true), "to": "tarla"}));
    assert_eq!((r["count"].as_u64(), r["skipped"].as_u64()), (Some(5), Some(0)));
    let mut t = texts(&e);
    t.sort();
    assert_eq!(t, ["1", "tarla", "tarla", "tarla payı", "tarla tarla arsalı"]);
    assert!(e.undo() && e.revision() == before);
}

/// T10.10–T10.12, T10.14: bağlı etiket köşe taşınınca aynı adımda; toplu ve kendiliğinden etiketleme.
#[test]
fn bound_labels() {
    let mut e = new();
    let a = square(&mut e, 0.0, 0.0, 10.0);
    square(&mut e, 100.0, 0.0, 20.0);
    run(&mut e, json!({"cmd": "add", "shapes": [{"kind": "text", "p": [5, 2, 0], "height": 1, "rot": 0, "text": "101/5"}], "layer": "A"}))
        .unwrap();
    run(&mut e, json!({"cmd": "add", "shapes": [{"kind": "point", "p": [200, 0, 12.345]}], "layer": "N"})).unwrap();
    styles(&mut e, |t| {
        t.labels = serde_json::from_value(json!([
            {"name": "Parsel", "target": "area", "form": "{ad}: {alan:1} m²", "height": 1},
            {"name": "Kot", "target": "point", "form": "{kot:2}", "height": 1}
        ]))
        .unwrap();
    });
    assert_eq!(note(&mut e, json!({"op": "labelAll", "style": "Parsel"})).unwrap().len(), 2);
    assert_eq!(note(&mut e, json!({"op": "labelAll", "style": "Kot"})).unwrap().len(), 1);
    assert_eq!(texts(&e), ["101/5", "101/5: 100.0 m²", "12.35", ": 400.0 m²"].map(str::to_owned).to_vec().tap_sort());
    // ikinci kez etiketlenmez
    assert!(note(&mut e, json!({"op": "labelAll", "style": "Parsel"})).is_err());
    let before = e.revision();
    drag(&mut e, a, 2, [10.0, 20.0]);
    assert!(texts(&e).contains(&"101/5: 150.0 m²".to_owned()));
    assert!(e.undo() && e.revision() == before && texts(&e).contains(&"101/5: 100.0 m²".to_owned()));
    // stil değişince yazı da
    styles(&mut e, |t| t.labels[1].form = "k={kot:1}".into());
    assert!(texts(&e).contains(&"k=12.3".to_owned()), "{:?}", texts(&e));
    // yeni nesne kendiliğinden
    styles(&mut e, |t| t.auto = serde_json::from_value(json!([{"style": "Kot", "layer": "NOKTA"}])).unwrap());
    let n = texts(&e).len();
    for (l, more) in [("NOKTA", 1), ("BASKA", 0)] {
        let k = texts(&e).len();
        call(&mut e, json!({"cmd": "add", "shapes": [{"kind": "point", "p": [300, 0, 1]}], "layer": l})).unwrap();
        assert_eq!(texts(&e).len(), k + more);
    }
    assert!(e.undo() && e.undo());
    assert_eq!(texts(&e).len(), n);
    there_and_back(&mut e);
}
trait Sorted {
    fn tap_sort(self) -> Self;
}
impl Sorted for Vec<String> {
    fn tap_sort(mut self) -> Self {
        self.sort();
        self
    }
}

/// T10.13: 5000 nokta etiketi 1 s içinde yerleşir; sayılan çakışma bağımsız sayımla aynıdır; elle taşınan yerinde kalır.
#[test]
fn five_thousand_labels() {
    let mut e = new();
    // 50 × 100 düzensiz nokta; etiket 2 m yüksek, ara ~9 m: ilk yerlerinde binlercesi çakışır
    let mut seed = 12345u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64
    };
    let shapes: Vec<Value> = (0..5000)
        .map(|k| json!({"kind": "point", "p": [(k % 100) as f64 * 9.0 + random() * 8.0, (k / 100) as f64 * 9.0 + random() * 8.0, 100.0 + random()]}))
        .collect();
    call(&mut e, json!({"cmd": "add", "shapes": shapes, "layer": "N"})).unwrap();
    styles(&mut e, |t| t.labels = serde_json::from_value(json!([{"name": "Kot", "form": "{kot:2}", "height": 2}])).unwrap());
    let made = ask(&mut e, json!({"op": "labelAll", "style": "Kot"}));
    assert_eq!(made["count"].as_u64(), Some(5000));
    let overlaps = |e: &Editor| {
        let mut b: Vec<[f64; 4]> = e
            .links()
            .keys()
            .map(|i| {
                let t = e.entity(*i).unwrap();
                let w = t.s[0].as_ref().unwrap().chars().count() as f64 * t.f[3] * 0.75;
                [t.f[7], t.f[8], t.f[7] + w, t.f[8] + t.f[3]]
            })
            .collect();
        b.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut n = 0;
        for (i, a) in b.iter().enumerate() {
            n += b[i + 1..].iter().take_while(|c| c[0] < a[2] - 1e-9).filter(|c| c[1] < a[3] - 1e-9 && a[1] < c[3] - 1e-9).count();
        }
        n
    };
    let first = overlaps(&e);
    // elle taşınan
    let id = *e.links().keys().next().unwrap();
    let moved = run(&mut e, json!({"cmd": "move", "ids": [id], "d": [-3, 1], "copy": false})).unwrap()[0];
    let place = e.entity(moved).unwrap().f;
    let t = Instant::now();
    let r = ask(&mut e, json!({"op": "declutter"}));
    let ms = t.elapsed().as_millis();
    println!("5000 etiket: {ms} ms, önce {first} çakışma, sonra {r}");
    assert!(first > 500);
    assert_eq!((r["overlaps"].as_u64(), overlaps(&e), r["locked"].as_u64()), (Some(0), 0, Some(1)));
    assert_eq!(e.entity(moved).unwrap().f, place);
    assert!(ms < 1000, "{ms} ms");
    // kaynağı taşınan etiket birlikte gider
    let (label, source) = e.links().iter().find(|l| l.1.placed).map(|l| (*l.0, l.1.source)).unwrap();
    let was = e.entity(label).unwrap().f;
    call(&mut e, json!({"cmd": "move", "ids": [source], "d": [5, 7], "copy": false})).unwrap();
    let now = *e.links().keys().next_back().unwrap();
    let now = e.entity(now).unwrap().f;
    assert!(near(now[7] - was[7], 5.0) && near(now[8] - was[8], 7.0));
}

fn block(e: &mut Editor) -> Vec<u32> {
    let c = add(e, json!({"kind": "circle", "c": [0, 0], "r": 1}));
    let t = note(e, json!({"op": "attribute", "p": [2, 0], "height": 1, "tag": "no", "prompt": "Numara", "default": "?"})).unwrap()[0];
    let h = note(e, json!({"op": "attribute", "p": [2, -2], "height": 1, "tag": "gizli", "prompt": "", "default": "x", "hidden": true}))
        .unwrap()[0];
    note(e, json!({"op": "define", "name": "Direk", "base": [0, 0], "ids": [c, t, h], "convert": true})).unwrap()
}

/// T9.01, T9.02, T9.04: tanımla, ekle, öznitelik.
#[test]
fn define_place_and_fill() {
    let mut e = new();
    // görünmez öznitelik seçilmez, bloğuyla birlikte durur
    let made = block(&mut e);
    assert_eq!((made.len(), texts(&e)), (2, vec!["?".to_owned()]));
    let list = ask(&mut e, json!({"op": "blocks", "lines": true}));
    assert_eq!((&list[0]["name"], &list[0]["count"], &list[0]["attributes"]), (&json!("DIREK"), &json!(1), &json!(["NO", "GIZLI"])));
    assert!(!list[0]["lines"].as_array().unwrap().is_empty());
    let fields = ask(&mut e, json!({"op": "blockFields", "name": "direk"}));
    assert_eq!(fields[0], json!({"tag": "NO", "prompt": "Numara", "default": "?", "hidden": false}));
    // döndürülmüş, aynalı, ölçekli
    let p = note(
        &mut e,
        json!({"op": "place", "name": "Direk", "seats": [{"p": [100, 50], "scale": [-2, 2], "rot": 90}], "values": {"no": "D-7"}, "layer": "ELK"}),
    )
    .unwrap();
    let t = e.entity(p[1]).unwrap();
    // (2,0) → aynada (−4,0) → 90° döner (0,−4)
    assert!(near(t.f[7].min(t.f[0]), 100.0) && near(t.f[1], 46.0) || near(t.f[8], 46.0), "{:?}", t.f);
    assert_eq!(texts(&e), ["?", "D-7"]);
    let table = ask(&mut e, json!({"op": "attributeTable", "name": "DIREK"}));
    assert_eq!((table["tags"].clone(), table["rows"][1]["values"].clone()), (json!(["NO", "GIZLI"]), json!(["D-7", "x"])));
    note(&mut e, json!({"op": "setAttributes", "id": p[0], "values": {"NO": "D-8"}})).unwrap();
    assert_eq!(texts(&e), ["?", "D-8"]);
    assert!(matches!(
        call(&mut e, json!({"cmd": "note", "job": {"op": "define", "name": "DIREK", "base": [0, 0], "ids": [0], "convert": false}})),
        Err(Fault::Taken)
    ));
    there_and_back(&mut e);
    // kullanılan blok temizlenmez, kullanılmayan temizlenir
    assert!(note(&mut e, json!({"op": "purge", "names": ["DIREK"]})).is_err());
    let ids = living(&mut e);
    run(&mut e, json!({"cmd": "delete", "ids": ids})).unwrap();
    note(&mut e, json!({"op": "purge", "names": ["DIREK"]})).unwrap();
    assert_eq!(ask(&mut e, json!({"op": "blocks"})), json!([]));
    there_and_back(&mut e);
}

/// T9.05: yerinde düzenleme bütün kopyalara, iç içe olana da yansır; tek adımdır; vazgeçince iz kalmaz.
#[test]
fn edit_in_place() {
    let mut e = new();
    let made = block(&mut e);
    note(&mut e, json!({"op": "place", "name": "DIREK", "seats": [{"p": [100, 0], "rot": 90}, {"p": [200, 0], "scale": [2, 2]}], "values": {"NO": "7"}})).unwrap();
    // başka bloğun içinde
    let inner = note(&mut e, json!({"op": "place", "name": "DIREK", "seats": [{"p": [300, 0]}]})).unwrap()[0];
    note(&mut e, json!({"op": "define", "name": "Grup", "base": [300, 0], "ids": [inner], "convert": true})).unwrap();
    let outside = add(&mut e, path(&[[0.0, 50.0], [9.0, 50.0]], false));
    let start = (e.revision(), texts(&e), living(&mut e));
    call(&mut e, json!({"cmd": "note", "job": {"op": "open", "id": made[0]}})).unwrap();
    assert_eq!(e.opened(), Some("DIREK"));
    // bloğun dışındaki nesne kilitlidir
    assert!(run(&mut e, json!({"cmd": "delete", "ids": [outside]})).is_err());
    call(&mut e, json!({"cmd": "note", "job": {"op": "close", "save": false}})).unwrap();
    assert_eq!((e.revision(), texts(&e), living(&mut e)), start);
    call(&mut e, json!({"cmd": "note", "job": {"op": "open", "id": made[0]}})).unwrap();
    add(&mut e, path(&[[-3.0, 0.0], [3.0, 0.0]], false));
    call(&mut e, json!({"cmd": "note", "job": {"op": "close", "save": true}})).unwrap();
    assert_eq!((e.opened(), texts(&e)), (None, start.1.clone()));
    let lines = ask(&mut e, json!({"op": "blocks", "lines": true}));
    let wide = |v: &Value| {
        v.as_array().unwrap().iter().flat_map(|l| l.as_array().unwrap()).map(|p| p[0].as_f64().unwrap().abs()).fold(0.0, f64::max)
    };
    assert!(lines.as_array().unwrap().iter().all(|b| near(wide(&b["lines"]), 3.0)));
    // yerleşimlerin çizgileri: 200'deki iki kat
    let far = living(&mut e)
        .into_iter()
        .flat_map(|i| outline(&mut e, i))
        .filter(|p| p[0] > 150.0 && p[0] < 250.0)
        .map(|p| p[0])
        .fold(0.0, f64::max);
    assert!(near(far, 206.0), "{far}");
    assert!(e.undo());
    assert_eq!((e.revision(), texts(&e), living(&mut e)), start);
    assert!(e.redo());
    there_and_back(&mut e);
}

/// T9.07: göreceli katman: içerik, yerleşim katmanının altına kayar; ilk tanım değişmez.
#[test]
fn relative_layers() {
    let mut e = new();
    block(&mut e);
    let seats = json!([{"p": [10, 0]}]);
    let p = note(&mut e, json!({"op": "place", "name": "DIREK", "seats": seats, "layer": "ELK", "relative": true})).unwrap()[0];
    assert_eq!(e.entity(p).unwrap().s[0].as_deref(), Some("DIREK$ELK"));
    let layers =
        |e: &Editor, n: &str| e.block_def(n).unwrap().entities.iter().map(|x| x.layer.clone().unwrap_or("0".into())).collect::<Vec<_>>();
    assert!(layers(&e, "DIREK$ELK").iter().any(|l| l == "ELK-A") && layers(&e, "DIREK").iter().any(|l| l == "A"));
    there_and_back(&mut e);
}

/// T9.08: kot sembolü noktanın, noktasız yerde yüzeyin kotunu; eğim oku iki noktanın eğimini gösterir ve aynı adımda değişir.
#[test]
fn smart_symbols() {
    let mut e = new();
    e.refresh(Outside { level: Some(Arc::new(|p| Some(100.0 + p[0] * 0.1))), ..Default::default() });
    call(
        &mut e,
        json!({"cmd": "add", "shapes": [{"kind": "point", "p": [5, 5, 123.456]}, {"kind": "point", "p": [15, 5, 122.456]}], "layer": "N"}),
    )
    .unwrap();
    let ids = living(&mut e);
    let sign = |s: &str, p: Value| json!({"op": "symbol", "sign": s, "points": p, "height": 1, "style": ""});
    note(&mut e, sign("level", json!([[5, 5]]))).unwrap();
    note(&mut e, sign("level", json!([[50, 0]]))).unwrap();
    note(&mut e, sign("slope", json!([[5, 5], [15, 5]]))).unwrap();
    let all = texts(&e).join(" | ");
    assert!(all.contains("123.46") && all.contains("105.00") && all.contains("10.0"), "{all}");
    run(&mut e, json!({"cmd": "props", "ids": [ids[0]], "z": 124.456})).unwrap();
    let all = texts(&e).join(" | ");
    assert!(all.contains("124.46") && all.contains("20.0"), "{all}");
    // yüzey değişince adım açılmaz
    let at = e.revision();
    e.refresh(Outside { level: Some(Arc::new(|_| Some(77.0))), ..Default::default() });
    assert!(texts(&e).join(" ").contains("77.00"));
    assert!(e.undo() && e.revision() != at);
}

/// T9.09, T9.10: sembol nesneyle gider; koda göre yerleşir, ikinci kez aynı noktaya konmaz.
#[test]
fn pinned_and_coded_symbols() {
    let mut e = new();
    block(&mut e);
    let shapes: Vec<Value> = (0..4).map(|k| json!({"kind": "point", "p": [k * 10 + 100, 0, 1]})).collect();
    call(&mut e, json!({"cmd": "add", "shapes": shapes, "layer": "N"})).unwrap();
    let ids: Vec<u32> = living(&mut e).into_iter().filter(|i| e.doc().entities.get(*i as usize).kind() == Kind::Point).collect();
    let mut codes = ["DIREK", "direk 0.4", "AGAC", "DIREK2"].into_iter();
    let ids = e
        .edit(&ids, |x| {
            x.s.resize(2, None);
            x.s[1] = codes.next().map(str::to_owned);
            true
        })
        .unwrap();
    let r = ask(&mut e, json!({"op": "codeList"}));
    assert_eq!(r.as_object().unwrap().len(), 4);
    let rules = json!([{"code": "Direk", "block": "DIREK"}]);
    let r = ask(&mut e, json!({"op": "codes", "rules": rules, "scale": 1}));
    assert_eq!((r["count"].as_u64(), r["left"].as_u64()), (Some(3), Some(1)));
    assert!(matches!(call(&mut e, json!({"cmd": "note", "job": {"op": "codes", "rules": rules, "scale": 1}})), Err(Fault::Nothing)));
    run(&mut e, json!({"cmd": "move", "ids": [ids[0]], "d": [0, 33], "copy": false})).unwrap();
    let there = |e: &Editor| e.notes().keys().map(|i| e.entity(*i).unwrap().f[1]).filter(|y| near(*y, 33.0)).count();
    assert_eq!(there(&e), 1);
    // öznitelik de birlikte
    let texts_at =
        living(&mut e).into_iter().filter(|i| e.entity(*i).unwrap().tag.is_some() && near(e.entity(*i).unwrap().f[1], 33.0)).count();
    assert_eq!(texts_at, 1);
    there_and_back(&mut e);
}

/// Notlar, stiller ve bloklar projeye yazılıp açılınca aynıdır ve canlı kalır.
#[test]
fn restored_from_the_project() {
    let mut e = new();
    let s = square(&mut e, 0.0, 0.0, 10.0);
    styles(&mut e, |t| t.dims = serde_json::from_value(json!([{"name": "A", "digits": 1}])).unwrap());
    note(&mut e, json!({"op": "dim", "kind": "auto", "style": "A", "picks": [{"p": [5, 0], "id": s}], "place": [5, -4]})).unwrap();
    block(&mut e);
    let saved = serde_json::to_string(&e.changes()).unwrap();
    let mut b = new();
    b.restore(&serde_json::from_str(&saved).unwrap(), true);
    assert_eq!((texts(&b), b.tables()), (texts(&e), e.tables()));
    let square = living(&mut b).into_iter().find(|i| b.entity(*i).unwrap().kind == Kind::LwPolyline).unwrap();
    drag(&mut b, square, 1, [12.0, 0.0]);
    assert!(texts(&b).contains(&"12.0".to_owned()), "{:?}", texts(&b));
    assert_eq!(ask(&mut b, json!({"op": "blocks"}))[0]["count"], json!(1));
}
