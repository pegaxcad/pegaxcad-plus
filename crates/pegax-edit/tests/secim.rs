//! Seçim ve yakalama (şartname Bölüm 4 ve 5): beklenen listeler elle, beklenen noktalar kapalı formülle bulunur.

use pegax_edit::{blank, Editor, Fault, Query, Request};
use pegax_model::{Entity, Kind};
use serde_json::{json, Value};

fn call(e: &mut Editor, v: Value) -> Result<Value, Fault> {
    let r: Request = serde_json::from_value(v.clone()).unwrap_or_else(|x| panic!("{x}: {v}"));
    e.call(r)
}
fn ids(v: &Value) -> Vec<u32> {
    v.as_array().unwrap_or_else(|| panic!("liste değil: {v}")).iter().map(|v| v.as_u64().unwrap() as u32).collect()
}
fn new() -> Editor {
    Editor::new(blank()).0
}
fn add(e: &mut Editor, layer: &str, shape: Value) -> u32 {
    ids(&call(e, json!({"cmd": "add", "shapes": [shape], "layer": layer})).unwrap()["added"])[0]
}
fn path(points: &[[f64; 2]], closed: bool) -> Value {
    json!({"kind": "path", "closed": closed, "points": points.iter().map(|p| [p[0], p[1], 0.0, 0.0]).collect::<Vec<_>>()})
}
fn line(e: &mut Editor, layer: &str, a: [f64; 2], b: [f64; 2]) -> u32 {
    add(e, layer, path(&[a, b], false))
}
fn square(e: &mut Editor, layer: &str, x: f64, y: f64, w: f64) -> u32 {
    add(e, layer, path(&[[x, y], [x + w, y], [x + w, y + w], [x, y + w]], true))
}
fn text(e: &mut Editor, layer: &str, x: f64, y: f64, s: &str) -> u32 {
    add(e, layer, json!({"kind": "text", "p": [x, y, 0], "height": 1, "text": s}))
}
fn point(e: &mut Editor, layer: &str, p: [f64; 3], name: &str, code: &str) -> u32 {
    add(e, layer, json!({"kind": "point", "p": p, "name": name, "code": code}))
}
fn poly(points: &[[f64; 2]]) -> Value {
    json!({"kind": "polygon", "points": points.iter().map(|p| [p[0], p[1], 0.0]).collect::<Vec<_>>()})
}
fn fenced(e: &mut Editor, fence: &Value, mode: &str) -> Vec<u32> {
    ids(&call(e, json!({"cmd": "fenced", "fence": fence, "mode": mode, "visible": []})).unwrap())
}
fn choose(e: &mut Editor, x: f64, y: f64, more: Value) -> Value {
    let mut r = json!({"cmd": "choose", "x": x, "y": y, "max": 6, "pixel": 1, "visible": []});
    r.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    call(e, r).unwrap()
}
fn order(v: &Value) -> Vec<u32> {
    v["list"].as_array().unwrap().iter().map(|c| c["id"].as_u64().unwrap() as u32).collect()
}

/// T4.02, T4.03, T4.04, T4.05: 1 birim = 1 ekran pikseli.
#[test]
fn a_click_is_resolved_by_distance_then_order() {
    let mut e = new();
    let a = line(&mut e, "A", [0.0, 0.0], [100.0, 0.0]);
    // kutunun içinde ve dışında
    assert_eq!(order(&choose(&mut e, 50.0, 5.9, json!({}))), [a]);
    assert!(order(&choose(&mut e, 50.0, 6.1, json!({}))).is_empty());
    assert_eq!(order(&choose(&mut e, 50.0, 11.9, json!({"max": 12}))), [a]);
    // 0,5 ve 3 px: sonradan ve üstte çizilen uzaktaki kazanmaz
    let b = line(&mut e, "A", [0.0, 3.5], [100.0, 3.5]);
    let r = choose(&mut e, 50.0, 0.5, json!({}));
    assert_eq!((order(&r), &r["ties"]), (vec![a, b], &json!(1)));
    // üst üste üç çizgi: üstteki önce; seçili olan sona gider; aynı sırada küçük olan
    let c = [
        line(&mut e, "A", [0.0, 50.0], [100.0, 50.0]),
        line(&mut e, "B", [0.0, 50.0], [100.0, 50.0]),
        line(&mut e, "B", [40.0, 50.4], [60.0, 50.4]),
    ];
    let r = choose(&mut e, 50.0, 50.0, json!({}));
    assert_eq!((order(&r), &r["ties"]), (vec![c[2], c[1], c[0]], &json!(3)));
    assert_eq!(order(&choose(&mut e, 50.0, 50.0, json!({"selected": [c[2]]}))), [c[1], c[0], c[2]]);
    assert_eq!(r["list"][2], json!({"id": c[0], "kind": "Line", "layer": "A", "length": 100.0}));
    // kilitli katman: seçilmez, adı söylenir; altında kilitsiz varsa o seçilir
    call(&mut e, json!({"cmd": "layer", "name": "B", "locked": true})).unwrap();
    assert_eq!(order(&choose(&mut e, 50.0, 50.0, json!({}))), [c[0]]);
    call(&mut e, json!({"cmd": "layer", "name": "A", "locked": true})).unwrap();
    let r = choose(&mut e, 50.0, 50.0, json!({}));
    assert_eq!((order(&r), r["locked"].as_str()), (vec![], Some("A")));
    let r = call(&mut e, json!({"cmd": "window", "a": [-1, -1], "b": [200, 200], "crossing": true, "visible": []})).unwrap();
    assert_eq!(r, json!([]));
}

#[test]
fn fills_and_parcels() {
    let mut e = new();
    let h = add(&mut e, "TARAMA", json!({"kind": "fill", "points": [[0, 0], [100, 0], [100, 100], [0, 100]]}));
    let p = square(&mut e, "PARSEL", 200.0, 0.0, 100.0);
    let inner = square(&mut e, "PARSEL", 220.0, 20.0, 40.0);
    square(&mut e, "YAPI", 230.0, 30.0, 20.0);
    // dolu nesne yalnız kenarından; ayarla içinden
    assert!(order(&choose(&mut e, 50.0, 50.0, json!({}))).is_empty());
    assert_eq!(order(&choose(&mut e, 50.0, 2.0, json!({}))), [h]);
    assert_eq!(order(&choose(&mut e, 50.0, 50.0, json!({"fill": true}))), [h]);
    // parselin içi, en küçüğünü seçer; yapının içi de parselindir
    assert!(order(&choose(&mut e, 280.0, 80.0, json!({}))).is_empty());
    assert_eq!(order(&choose(&mut e, 280.0, 80.0, json!({"areas": ["PARSEL"]}))), [p]);
    assert_eq!(order(&choose(&mut e, 240.0, 40.0, json!({"areas": ["parsel"]}))), [inner]);
}

/// T4.07, T4.08.
#[test]
fn windows_take_exactly_what_they_should() {
    let mut e = new();
    let inside = line(&mut e, "A", [10.0, 10.0], [20.0, 20.0]);
    let across = line(&mut e, "A", [15.0, 15.0], [80.0, 15.0]);
    // sınır kutusu pencereye değer, kendisi değmez
    let diagonal = line(&mut e, "A", [0.0, 60.0], [60.0, 0.0]);
    let round = add(&mut e, "A", json!({"kind": "circle", "c": [15, 15], "r": 100}));
    let edge = line(&mut e, "A", [25.0, 0.0], [25.0, 9.0]);
    let mut w = |crossing: bool| {
        ids(&call(&mut e, json!({"cmd": "window", "a": [5, 5], "b": [25, 25], "crossing": crossing, "visible": []})).unwrap())
    };
    assert_eq!(w(false), [inside]);
    assert_eq!(w(true), [inside, across, edge]);
    let _ = (diagonal, round);
}

/// T4.09, T4.10, T4.11.
#[test]
fn fences_and_their_modes() {
    let mut e = new();
    // üçgen kement: (0,0) (40,0) (0,40)
    let inside = line(&mut e, "A", [5.0, 5.0], [10.0, 10.0]);
    let across = line(&mut e, "A", [5.0, 20.0], [50.0, 20.0]);
    // üçgenin kutusunda ama dışında
    let corner = line(&mut e, "A", [30.0, 30.0], [38.0, 38.0]);
    let far = square(&mut e, "A", 100.0, 100.0, 10.0);
    // çiti bütünüyle saran kare: sınırı değmez
    let around = square(&mut e, "A", -50.0, -50.0, 120.0);
    let tri = poly(&[[0.0, 0.0], [40.0, 0.0], [0.0, 40.0]]);
    let all = [inside, across, corner, far, around];
    for (mode, want) in [
        ("inside", vec![inside]),
        ("crossing", vec![inside, across]),
        ("clip", vec![inside, across]),
        ("outside", vec![corner, far, around]),
        ("outsideCrossing", vec![across, corner, far, around]),
        ("outsideClip", vec![across, corner, far, around]),
    ] {
        assert_eq!(fenced(&mut e, &tri, mode), want, "{mode}");
    }
    // beş şekil
    let rect = poly(&[[0.0, 0.0], [40.0, 0.0], [40.0, 40.0], [0.0, 40.0]]);
    assert_eq!(fenced(&mut e, &rect, "inside"), [inside, corner]);
    assert_eq!(fenced(&mut e, &rect, "crossing"), [inside, across, corner]);
    let circle = json!({"kind": "circle", "c": [34, 34], "r": 6});
    assert_eq!(fenced(&mut e, &circle, "inside"), [corner]);
    assert_eq!(fenced(&mut e, &json!({"kind": "circle", "c": [34, 34], "r": 14.1}), "crossing"), [across, corner]);
    let object = call(&mut e, json!({"cmd": "fenceOf", "id": far})).unwrap();
    assert_eq!(object, poly(&[[100.0, 100.0], [110.0, 100.0], [110.0, 110.0], [100.0, 110.0]]));
    // kendi sınırının üstünde olan içeridedir
    assert_eq!(fenced(&mut e, &object, "inside"), [far]);
    let cut = json!({"kind": "line", "points": [[20, 0, 0], [20, 60, 0], [105, 105, 0]]});
    assert_eq!(fenced(&mut e, &cut, "crossing"), [across, far, around]);
    assert_eq!(fenced(&mut e, &cut, "outside"), [inside, corner]);
    assert_eq!(all.len(), 5);
    // geçersiz çit
    let bad = call(&mut e, json!({"cmd": "fenced", "fence": poly(&[[0.0, 0.0], [1.0, 1.0]]), "mode": "inside", "visible": []}));
    assert_eq!(bad, Err(Fault::Invalid));
}

fn close(a: &[f64], b: &[f64]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9), "{a:?} ≠ {b:?}");
}

/// T4.12: gerçek büyüklükte koordinatlarla; kesişimler kapalı formülle.
#[test]
fn clipping_with_a_parcel() {
    let (x, y) = (465_000.0, 4_204_000.0);
    let mut e = new();
    let parcel = add(&mut e, "PARSEL", path(&[[x, y], [x + 40.0, y], [x + 40.0, y + 30.0], [x, y + 30.0]], true));
    // eğimli çizgi: kot da orantıyla
    let l = add(&mut e, "A", json!({"kind": "path", "points": [[x - 10.0, y + 5.0, 100, 0], [x + 70.0, y + 45.0, 180, 0]]}));
    // üst kenarı kesen çember: kesişimde x = ±√(10² − 6²) = ±8
    let c = add(&mut e, "A", json!({"kind": "circle", "c": [x + 20.0, y + 24.0], "r": 10}));
    let t = text(&mut e, "A", x + 39.0, y + 10.0, "kesilmeyen yazı");
    let out = line(&mut e, "A", [x + 50.0, y], [x + 60.0, y]);
    let object = call(&mut e, json!({"cmd": "fenceOf", "id": parcel})).unwrap();

    let p = call(&mut e, json!({"cmd": "fencePreview", "fence": object, "mode": "clip", "visible": []})).unwrap();
    assert_eq!((&p["count"], &p["cut"], &p["whole"]), (&json!(4), &json!(2), &json!(1)));

    let r =
        call(&mut e, json!({"cmd": "fenceMove", "fence": object, "mode": "clip", "visible": [], "d": [1000, 0], "copy": true})).unwrap();
    let made: Vec<Entity> = ids(&r["added"]).into_iter().map(|i| e.entity(i).unwrap()).collect();
    assert_eq!(made.iter().map(|m| m.kind).collect::<Vec<_>>(), [Kind::LwPolyline, Kind::Line, Kind::Arc, Kind::Text]);
    let k = x + 1000.0;
    // x + 0: y = 10, kot 110; üst kenar y = 30: x = 40, kot 150
    close(&made[1].f, &[k, y + 10.0, 110.0, k + 40.0, y + 30.0, 150.0]);
    close(&made[2].f[..4], &[k + 20.0, y + 24.0, 0.0, 10.0]);
    let (a, b) = (made[2].f[4].to_radians(), made[2].f[5].to_radians());
    close(&[10.0 * a.cos(), 10.0 * a.sin(), 10.0 * b.cos(), 10.0 * b.sin()], &[-8.0, 6.0, 8.0, 6.0]);
    call(&mut e, json!({"cmd": "undo"})).unwrap();

    // silince dışarıda kalan parçalar durur
    call(&mut e, json!({"cmd": "fenceDelete", "fence": object, "mode": "clip", "visible": []})).unwrap();
    let left: Vec<Entity> = e.on_layers(&[]).into_iter().map(|i| e.entity(i).unwrap()).collect();
    assert_eq!(left.len(), 4);
    assert_eq!(left[0], e.entity(out).unwrap());
    close(&left[1].f, &[x - 10.0, y + 5.0, 100.0, x, y + 10.0, 110.0]);
    close(&left[2].f, &[x + 40.0, y + 30.0, 150.0, x + 70.0, y + 45.0, 180.0]);
    assert!([parcel, l, c, t].iter().all(|i| e.entity(*i).is_err()));
    // tek adımdır ve geçmişte sayısı yazar
    let h = call(&mut e, json!({"cmd": "history"})).unwrap();
    assert_eq!(h["steps"].as_array().unwrap().last().unwrap()["count"], 4);
    call(&mut e, json!({"cmd": "undo"})).unwrap();
    assert_eq!(e.on_layers(&[]), [parcel, l, c, t, out]);

    // taşıyınca içerideki parça gider, dışarıdaki kalır: toplam boy değişmez
    let length = |e: &Editor| -> f64 {
        e.on_layers(&[]).into_iter().filter_map(|i| pegax_edit::to_track(&e.entity(i).unwrap())).map(|t| t.length()).sum()
    };
    let before = length(&e);
    call(&mut e, json!({"cmd": "fenceMove", "fence": object, "mode": "clip", "visible": [], "d": [0, 500], "copy": false})).unwrap();
    assert!((length(&e) - before).abs() < 1e-8);
    call(&mut e, json!({"cmd": "undo"})).unwrap();
    // dışında + kırp, tersini siler
    call(&mut e, json!({"cmd": "fenceDelete", "fence": object, "mode": "outsideClip", "visible": []})).unwrap();
    let kept: Vec<Kind> = e.on_layers(&[]).into_iter().map(|i| e.entity(i).unwrap().kind).collect();
    assert_eq!(kept, [Kind::LwPolyline, Kind::Text, Kind::Line, Kind::Arc]);
    // açık çizgiyle kırpılmaz
    let open = json!({"kind": "line", "points": [[x, y, 0], [x + 1.0, y + 50.0, 0]]});
    assert_eq!(call(&mut e, json!({"cmd": "fenceDelete", "fence": open, "mode": "clip", "visible": []})), Err(Fault::Unsupported));
}

#[test]
fn clipping_a_hatch_keeps_its_area() {
    let mut e = new();
    add(&mut e, "T", json!({"kind": "fill", "points": [[0, 0], [100, 0], [100, 100], [0, 100]]}));
    let area = |e: &Editor, i: u32| {
        let h = e.entity(i).unwrap().hatch.unwrap();
        let ring = |l: &Vec<f64>| {
            let n = l.len() / 2;
            (0..n).map(|k| l[2 * k] * l[2 * ((k + 1) % n) + 1] - l[2 * ((k + 1) % n)] * l[2 * k + 1]).sum::<f64>() / 2.0
        };
        h.loops.iter().map(ring).sum::<f64>().abs()
    };
    let tri = poly(&[[50.0, 50.0], [150.0, 50.0], [50.0, 150.0]]);
    let r = call(&mut e, json!({"cmd": "fenceMove", "fence": tri, "mode": "clip", "visible": [], "d": [500, 0], "copy": false})).unwrap();
    let made = ids(&r["added"]);
    // yanıtta taşınan parça, çizimde kalan da var
    assert_eq!(made.len(), 1);
    let rest: Vec<u32> = e.on_layers(&[]).into_iter().filter(|i| *i != made[0]).collect();
    assert_eq!(rest.len(), 1);
    assert!((area(&e, made[0]) - 2500.0).abs() < 1e-6 && (area(&e, rest[0]) - 7500.0).abs() < 1e-6);
}

/// Sorguların denendiği çizim; adıyla kimlik.
fn town() -> (Editor, impl Fn(&[&str]) -> Vec<u32>) {
    let mut e = new();
    let mut all: Vec<(&str, u32)> = vec![];
    let mut put = |n, i| all.push((n, i));
    put("uzun", line(&mut e, "YOL_KENAR", [0.0, 0.0], [60.0, 0.0]));
    put("kısa", line(&mut e, "YOL_KENAR", [0.0, 10.0], [40.0, 10.0]));
    put("eksen", line(&mut e, "YOL_EKSEN", [0.0, 5.0], [60.0, 5.0]));
    put("parsel4", square(&mut e, "PARSEL", 100.0, 0.0, 50.0));
    put("parsel5", square(&mut e, "PARSEL", 150.0, 0.0, 50.0));
    put("ad4", text(&mut e, "PARSEL_NO", 124.0, 24.0, "128/4"));
    // uzunca: yakın yapı eksene 20 m'den yakın, öteki uzak
    put("bina1", square(&mut e, "BİNA", 0.0, 22.0, 10.0));
    put("bina2", square(&mut e, "BİNA", 0.0, 60.0, 10.0));
    put("P1", point(&mut e, "NOKTA", [110.0, 10.0, 921.0], "P1", "AĞAÇ"));
    put("P2", point(&mut e, "NOKTA", [120.0, 40.0, 930.0], "P2", "AĞAÇ"));
    put("P3", point(&mut e, "NOKTA", [160.0, 10.0, 922.5], "P3", "DİREK"));
    put("P47", point(&mut e, "NOKTA", [300.0, 300.0, 0.0], "P47", ""));
    put("daire", add(&mut e, "0", json!({"kind": "circle", "c": [300, 300], "r": 5})));
    // kapanması unutulmuş ve gerçekten açık
    put("açık", add(&mut e, "0", path(&[[400.0, 0.0], [450.0, 0.0], [450.0, 50.0], [400.0, 50.0], [400.0, 2.0]], false)));
    put("zikzak", add(&mut e, "0", path(&[[500.0, 0.0], [550.0, 0.0], [550.0, 50.0], [600.0, 50.0]], false)));
    put("kelebek", add(&mut e, "0", path(&[[700.0, 0.0], [750.0, 50.0], [750.0, 0.0], [700.0, 50.0]], true)));
    // ters yönde aynı çizgi
    put("ikiz", line(&mut e, "0", [60.0, 0.0], [0.0, 0.0]));
    put("not", text(&mut e, "NOT", 300.0, 400.0, "Yol kenarı ölçüsü"));
    let red = all.iter().find(|a| a.0 == "kısa").unwrap().1;
    call(&mut e, json!({"cmd": "props", "ids": [red], "color": 1})).unwrap();
    all.iter_mut().find(|a| a.0 == "kısa").unwrap().1 = e.on_layers(&[]).into_iter().max().unwrap();
    let of = move |n: &[&str]| {
        let mut v: Vec<u32> = n.iter().map(|n| all.iter().find(|a| a.0 == *n).unwrap_or_else(|| panic!("{n}")).1).collect();
        v.sort_unstable();
        v
    };
    (e, of)
}
fn ask(e: &mut Editor, text: &str) -> Value {
    let fence = json!({"kind": "circle", "c": [300, 300], "r": 20});
    let selection = [e.on_layers(&[])[2]];
    call(e, json!({"cmd": "ask", "text": text, "visible": [], "selection": selection, "fence": fence})).unwrap()
}

/// T4.20: 40 ifade ve 10 hatalı ifade.
#[test]
fn query_language() {
    let (mut e, of) = town();
    let points = ["P1", "P2", "P3", "P47"];
    let lines = ["uzun", "kısa", "eksen", "ikiz"];
    let closed = ["parsel4", "parsel5", "bina1", "bina2", "kelebek"];
    let good: Vec<(&str, Vec<&str>)> = vec![
        ("tür = nokta", points.to_vec()),
        ("type = point", points.to_vec()),
        ("TÜR=NOKTA", points.to_vec()),
        ("tür = çizgi", lines.to_vec()),
        ("tür = poligon", closed.to_vec()),
        ("tür = çoklu çizgi ve kapalı = hayır", vec!["açık", "zikzak"]),
        ("tür = daire veya tür = yazı", vec!["daire", "ad4", "not"]),
        ("tür != nokta ve katman = NOKTA", vec![]),
        ("katman = YOL_KENAR", vec!["uzun", "kısa"]),
        ("katman = YOL_KENAR ve uzunluk > 50", vec!["uzun"]),
        ("layer = yol_kenar and length <= 40", vec!["kısa"]),
        ("katman = YOL*", vec!["uzun", "kısa", "eksen"]),
        ("katman içerir EKSEN", vec!["eksen"]),
        ("katman ile başlar YOL ve değil renk = kırmızı", vec!["uzun", "eksen"]),
        ("layer starts with YOL and color = 1", vec!["kısa"]),
        ("katman = bina", vec!["bina1", "bina2"]),
        ("renk = kırmızı", vec!["kısa"]),
        ("renk != katman", vec!["kısa"]),
        ("çizgitipi = continuous ve tür = daire", vec!["daire"]),
        ("uzunluk = 60", vec!["uzun", "eksen", "ikiz"]),
        ("uzunluk arasında 35 45", vec!["kısa", "bina1", "bina2"]),
        ("length between 35 and 45", vec!["kısa", "bina1", "bina2"]),
        ("alan >= 2500", vec!["parsel4", "parsel5"]),
        ("alan < 80", vec!["daire", "kelebek"]),
        ("kapalı", vec!["parsel4", "parsel5", "bina1", "bina2", "kelebek", "daire"]),
        ("kot arasında 920 925", vec!["P1", "P3"]),
        ("kot > 920,5 ve kot < 922", vec!["P1"]),
        ("kod = ağaç", vec!["P1", "P2"]),
        ("kod != ağaç", vec!["P3"]),
        ("no = P47", vec!["P47"]),
        ("no ile başlar P ve (kod = DİREK veya kot = 930)", vec!["P2", "P3"]),
        ("yazı içerir \"kenarı ölç\"", vec!["not"]),
        ("yarıçap = 5", vec!["daire"]),
        ("tür = nokta ve içinde(parsel 128/4) ve kot arasında 920 925", vec!["P1"]),
        ("inside(parcel 128/4) and type = point", vec!["P1", "P2"]),
        ("içinde(çit)", vec!["daire", "P47"]),
        ("tür = nokta ve dışında(parsel 128/4)", vec!["P3", "P47"]),
        ("kesişir(seçim) ve değil tür = nokta", vec!["parsel5", "ad4"]),
        ("uzaklık(nokta P47) < 5.5", vec!["daire"]),
        ("tür = nokta ve distance(point P1) >= 50", vec!["P3", "P47"]),
    ];
    assert_eq!(good.len(), 40);
    for (q, want) in good {
        let r = ask(&mut e, q);
        assert_eq!(r["ids"], json!(of(&want)), "{q}: {r}");
    }
    // hata ve yeri: metindeki parça
    let bad = [
        ("", "empty", ""),
        ("renkk = 3", "field", "renkk"),
        ("tür = noktaa", "kind", "noktaa"),
        ("uzunluk > elli", "number", "elli"),
        ("uzunluk 50", "operator", "50"),
        ("katman = YOL uzunluk > 50", "join", "uzunluk"),
        ("(tür = nokta", "end", ""),
        ("tür = nokta ve", "end", ""),
        ("içinde(parsel 999/9)", "missing", "parsel 999/9"),
        ("yazı = \"açık", "quote", "\"açık"),
    ];
    for (q, code, part) in bad {
        let r = ask(&mut e, q);
        let m = &r["error"];
        let (from, to) = (m["from"].as_u64().unwrap_or(999) as usize, m["to"].as_u64().unwrap_or(999) as usize);
        let found: String = q.chars().skip(from).take(to.saturating_sub(from)).collect();
        assert_eq!((m["code"].as_str(), &found[..]), (Some(code), part), "{q}: {r}");
        if part.is_empty() {
            assert_eq!(from, q.chars().count());
        }
    }
    assert!(Query::parse("tür = nokta)").is_err() && Query::parse("içinde(uzay)").is_err() && Query::parse("ve").is_err());
}

/// T4.21: beklenenler, çizimin kuruluşundan ve burada ayrıca yapılan hesaptan.
#[test]
fn engineering_queries() {
    let (mut e, of) = town();
    let mut on = |q: &str, want: &[&str]| assert_eq!(ask(&mut e, q)["ids"], json!(of(want)), "{q}");
    on("tür = nokta ve içinde(parsel 128/4)", &["P1", "P2"]);
    // bina1'in alt kenarı eksenden 17, bina2'ninki 55 m
    on("katman = BİNA ve uzaklık(katman YOL_EKSEN) < 20", &["bina1"]);
    on("tür = nokta ve kot arasında 920 925", &["P1", "P3"]);
    on("açık poligon", &["açık"]);
    on("çift nesne", &["ikiz"]);
    on("katman = PARSEL ve etiketsiz", &["parsel5"]);
    on("kendini kesen", &["kelebek"]);
    on("sıfır uzunluk", &[]);
    // rastgele noktalarla: içinde ve uzaklık, tek tek hesapla aynı
    let mut e = new();
    let ring = [[10.0, 10.0], [90.0, 20.0], [60.0, 50.0], [80.0, 90.0], [20.0, 70.0]];
    add(&mut e, "P", path(&ring, true));
    text(&mut e, "AD", 40.0, 40.0, "7");
    let mut seed = 11u64;
    let mut random = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as f64 / (1u64 << 31) as f64 * 100.0
    };
    let shapes: Vec<Value> = (0..3000).map(|_| json!({"kind": "point", "p": [random(), random(), 0]})).collect();
    let list = ids(&call(&mut e, json!({"cmd": "add", "shapes": shapes})).unwrap()["added"]);
    let edges = (0..5).map(|i| (ring[i], ring[(i + 1) % 5]));
    let away = |p: [f64; 2]| {
        let one = |(a, b): ([f64; 2], [f64; 2])| {
            let d = [b[0] - a[0], b[1] - a[1]];
            let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
            (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1])
        };
        edges.clone().map(one).fold(f64::INFINITY, f64::min)
    };
    // açı toplamı: içeride ±2π, dışarıda 0
    let within = |p: [f64; 2]| {
        let turn = |(a, b): ([f64; 2], [f64; 2])| {
            let (u, v) = ([a[0] - p[0], a[1] - p[1]], [b[0] - p[0], b[1] - p[1]]);
            (u[0] * v[1] - u[1] * v[0]).atan2(u[0] * v[0] + u[1] * v[1])
        };
        edges.clone().map(turn).sum::<f64>().abs() > 3.0
    };
    let at = |e: &Editor, i: u32| {
        let f = e.entity(i).unwrap().f;
        [f[0], f[1]]
    };
    let inside: Vec<u32> = list.iter().copied().filter(|i| within(at(&e, *i))).collect();
    let near: Vec<u32> = list.iter().copied().filter(|i| within(at(&e, *i)) || away(at(&e, *i)) < 7.0).collect();
    assert!(inside.len() > 500 && near.len() > inside.len() + 300);
    assert_eq!(ask(&mut e, "tür = nokta ve içinde(parsel 7)")["ids"], json!(inside));
    assert_eq!(ask(&mut e, "tür = nokta ve uzaklık(parsel 7) < 7")["ids"], json!(near));
}

/// T4.19.
#[test]
fn similar_by_chosen_properties() {
    let mut e = new();
    let a = point(&mut e, "A", [0.0; 3], "1", "AĞAÇ");
    let b = point(&mut e, "A", [1.0; 3], "2", "DİREK");
    let c = point(&mut e, "B", [2.0; 3], "3", "AĞAÇ");
    line(&mut e, "A", [0.0, 0.0], [1.0, 1.0]);
    let red = ids(&call(&mut e, json!({"cmd": "props", "ids": [b], "color": 1})).unwrap()["added"])[0];
    let mut like = |by: Value| {
        let mut r = json!({"cmd": "similar", "ids": [a], "visible": []});
        if !by.is_null() {
            r["by"] = by;
        }
        ids(&call(&mut e, r).unwrap())
    };
    assert_eq!(like(Value::Null), [a, red]);
    assert_eq!(like(json!([])), [a, c, red]);
    assert_eq!(like(json!(["code"])), [a, c]);
    assert_eq!(like(json!(["color"])), [a, c]);
    assert_eq!(like(json!(["layer", "color"])), [a]);
}

/// T4.23: grup, üyeleri değişse de geri alınsa da aynı nesnelerindir.
#[test]
fn named_groups() {
    let mut e = new();
    let v: Vec<u32> = (0..4).map(|k| line(&mut e, "A", [0.0, k as f64], [10.0, k as f64])).collect();
    call(&mut e, json!({"cmd": "group", "name": "cephe", "ids": [v[0], v[2]]})).unwrap();
    let with = |e: &mut Editor, i: u32| ids(&call(e, json!({"cmd": "withGroups", "ids": [i]})).unwrap());
    assert_eq!(with(&mut e, v[2]), [v[2], v[0]]);
    assert_eq!(with(&mut e, v[1]), [v[1]]);
    let moved = ids(&call(&mut e, json!({"cmd": "move", "ids": [v[0]], "d": [0, 50], "copy": false})).unwrap()["added"])[0];
    assert_eq!(with(&mut e, moved), [moved, v[2]]);
    // kopya gruba girmez, bölünen parçalar girer
    let copy = ids(&call(&mut e, json!({"cmd": "move", "ids": [moved], "d": [0, 5], "copy": true})).unwrap()["added"])[0];
    assert_eq!(with(&mut e, copy), [copy]);
    let parts = ids(&call(&mut e, json!({"cmd": "split", "id": moved, "x": 4, "y": 50})).unwrap()["added"]);
    assert_eq!(with(&mut e, v[2]).len(), 3);
    assert_eq!(with(&mut e, parts[1]).len(), 3);
    // önceki seçime dönüş: silinen halin yerine yaşayan parçaları
    let heirs = ids(&call(&mut e, json!({"cmd": "heirs", "ids": [v[1], moved]})).unwrap());
    assert_eq!(heirs, [v[1], parts[0], parts[1]]);
    // projeye yazılıp geri gelir
    let changes = e.changes();
    let mut again = new();
    again.restore(&changes, true);
    let g = again.groups();
    assert_eq!((g.len(), &g[0].name[..], g[0].ids.len()), (1, "cephe", 3));
    for _ in 0..3 {
        call(&mut e, json!({"cmd": "undo"})).unwrap();
    }
    assert_eq!(with(&mut e, v[2]), [v[2], v[0]]);
    call(&mut e, json!({"cmd": "undo"})).unwrap();
    assert!(e.groups().is_empty());
    call(&mut e, json!({"cmd": "redo"})).unwrap();
    call(&mut e, json!({"cmd": "group", "name": "cephe", "ids": []})).unwrap();
    assert!(e.groups().is_empty());
}

/// T4.24: küme her adımda, sorgunun baştan verdiği sonuçtur.
#[test]
fn live_sets_follow_the_drawing() {
    let mut e = new();
    let list = json!([["uzunlar", "katman = YOL ve uzunluk > 50"], ["ikizler", "çift nesne"], ["bozuk", "tür ="]]);
    call(&mut e, json!({"cmd": "sets", "list": list})).unwrap();
    let count = |v: &Value| v["sets"].as_array().unwrap().iter().map(|s| s["count"].as_u64().unwrap()).collect::<Vec<_>>();
    let l = json!({"cmd": "add", "layer": "YOL", "shapes": [path(&[[0.0, 0.0], [60.0, 0.0]], false)]});
    let r = call(&mut e, l.clone()).unwrap();
    assert_eq!(count(&r), [1, 0, 0]);
    let id = ids(&r["added"])[0];
    assert_eq!(count(&call(&mut e, l).unwrap()), [2, 1, 0]);
    let r = call(&mut e, json!({"cmd": "props", "ids": [id], "layer": "SU"})).unwrap();
    assert_eq!(count(&r), [1, 1, 0]);
    assert_eq!(count(&call(&mut e, json!({"cmd": "undo"})).unwrap()), [2, 1, 0]);
    let short = call(&mut e, json!({"cmd": "scale", "ids": [id], "c": [0, 0], "k": 0.5, "copy": false})).unwrap();
    assert_eq!(count(&short), [1, 0, 0]);
    let r = call(&mut e, json!({"cmd": "scale", "ids": short["added"], "c": [0, 0], "k": 3, "copy": false})).unwrap();
    assert_eq!(count(&r), [2, 0, 0]);
    // ad değişince kural da başka sonuç verir
    assert_eq!(count(&call(&mut e, json!({"cmd": "renameLayer", "name": "YOL", "to": "CADDE"})).unwrap()), [0, 0, 0]);
    let q = Query::parse("katman = CADDE").unwrap();
    assert_eq!(e.ask(&q, &Default::default(), &[]).unwrap().len(), 2);
}

/// T5.01, T5.06, T5.07: her türün noktası kapalı formülle.
#[test]
fn every_kind_of_snap() {
    let (x, y) = (465_000.0, 4_204_000.0);
    let mut e = new();
    let at = |p: [f64; 2]| [x + p[0], y + p[1]];
    line(&mut e, "A", at([0.0, 0.0]), at([10.0, 10.0]));
    line(&mut e, "A", at([0.0, 6.0]), at([6.0, 0.0]));
    add(&mut e, "A", json!({"kind": "circle", "c": at([30.0, 0.0]), "r": 5, "z": 7}));
    point(&mut e, "N", [x + 50.0, y, 921.25], "P47", "");
    text(&mut e, "Y", x + 60.0, y, "yazı");
    // uzantıları (80, 20)'de kesişen iki çizgi
    line(&mut e, "A", at([80.0, 0.0]), at([80.0, 18.0]));
    line(&mut e, "A", at([70.0, 20.0]), at([78.0, 20.0]));
    // yamuk: ağırlık merkezi x = 100 + (a² + ab + b²) / 3(a + b)  (dik yamuk)
    add(&mut e, "PARSEL", path(&[at([100.0, 0.0]), at([112.0, 0.0]), at([106.0, 9.0]), at([100.0, 9.0])], true));
    text(&mut e, "AD", x + 103.0, y + 3.0, "128/4");
    let mut snap = |p: [f64; 2], from: Option<[f64; 2]>, only: Value| {
        let kinds = json!([
            "end",
            "mid",
            "center",
            "node",
            "quadrant",
            "intersection",
            "apparent",
            "perpendicular",
            "tangent",
            "insertion",
            "centroid",
            "corner",
            "nearest"
        ]);
        let [px, py] = at(p);
        call(
            &mut e,
            json!({"cmd": "snaps", "x": px, "y": py, "max": 0.5, "from": from.map(at), "visible": [], "kinds": kinds, "only": only}),
        )
        .unwrap()
    };
    let is = |v: &Value, k: &str, p: [f64; 2]| {
        let s = v.as_array().unwrap().iter().find(|s| s["kind"] == k).unwrap_or_else(|| panic!("{k} yok: {v}")).clone();
        let far = (s["x"].as_f64().unwrap() - x - p[0]).hypot(s["y"].as_f64().unwrap() - y - p[1]);
        assert!(far < 1e-9, "{k}: {far:e}");
        s
    };
    is(&snap([0.1, 0.2], None, Value::Null), "end", [0.0, 0.0]);
    is(&snap([5.1, 5.0], None, Value::Null), "mid", [5.0, 5.0]);
    is(&snap([3.1, 3.1], None, Value::Null), "intersection", [3.0, 3.0]);
    assert_eq!(is(&snap([30.2, 0.1], None, Value::Null), "center", [30.0, 0.0])["z"], 7.0);
    is(&snap([30.2, 5.1], None, Value::Null), "quadrant", [30.0, 5.0]);
    let n = is(&snap([50.1, 0.1], None, Value::Null), "node", [50.0, 0.0]);
    assert_eq!((&n["label"], &n["z"], &n["from"]), (&json!("P47"), &json!(921.25), &json!("object")));
    assert_eq!(is(&snap([60.1, 0.1], None, Value::Null), "insertion", [60.0, 0.0])["from"], Value::Null);
    is(&snap([80.1, 20.1], None, Value::Null), "apparent", [80.0, 20.0]);
    is(&snap([8.1, 7.9], Some([16.0, 0.0]), Value::Null), "perpendicular", [8.0, 8.0]);
    // (43, 0)'dan r = 5 dairesine: değme noktası merkezden r²/d = 25/13 ileride, r√(d² − r²)/d = 60/13 yukarıda
    is(&snap([31.9, 4.7], Some([43.0, 0.0]), Value::Null), "tangent", [30.0 + 25.0 / 13.0, 60.0 / 13.0]);
    is(&snap([7.0, 7.2], None, Value::Null), "nearest", [7.1, 7.1]);
    // (12·9 dikdörtgenin üstten 6 kısalmışı) x̄ = (12² + 12·6 + 6²) / 3(12 + 6), ȳ = 9(12 + 2·6) / 3(12 + 6)
    is(&snap([104.7, 4.1], None, Value::Null), "centroid", [100.0 + 252.0 / 54.0, 4.0]);
    assert_eq!(is(&snap([106.1, 9.1], None, Value::Null), "corner", [106.0, 9.0])["label"], "128/4 / 3");
    // öncelik: uç, kendisi kadar yakın "en yakın"ın önünde; hepsi sırayla gelir
    let v = snap([0.0, 0.0], None, Value::Null);
    assert_eq!(v[0]["kind"], "end");
    // tek seferlik: dairenin üstünden merkezi
    is(&snap([35.0, 0.2], None, json!("center")), "center", [30.0, 0.0]);
    // açık olmayan tür önerilmez
    assert_eq!(
        call(&mut e, json!({"cmd": "snaps", "x": x, "y": y, "max": 0.5, "from": null, "visible": [], "kinds": ["mid"]})).unwrap(),
        json!([])
    );
    // kullanıcının sırası: en yakın önce
    let r = call(
        &mut e,
        json!({"cmd": "snaps", "x": x + 0.2, "y": y + 0.2, "max": 0.5, "from": null, "visible": [], "order": ["nearest", "end"]}),
    )
    .unwrap();
    assert_eq!((&r[0]["kind"], &r[1]["kind"]), (&json!("nearest"), &json!("end")));

    // aynı yerde uç ve kesişim: ikisi de listede, uç önce
    let mut e = new();
    line(&mut e, "A", [0.0, 0.0], [10.0, 0.0]);
    line(&mut e, "A", [10.0, 0.0], [10.0, 10.0]);
    let r = call(&mut e, json!({"cmd": "snaps", "x": 10.1, "y": 0.1, "max": 0.5, "from": null, "visible": []})).unwrap();
    let kinds: Vec<&str> =
        r.as_array().unwrap().iter().filter(|s| s["x"] == 10.0 && s["y"] == 0.0).map(|s| s["kind"].as_str().unwrap()).collect();
    assert_eq!(kinds, ["end", "intersection"]);
}

/// T4.12: komşu parselin ortak kenarı kesilmez.
#[test]
fn clipping_leaves_the_neighbour_whole() {
    let mut e = new();
    let (a, b) = (square(&mut e, "P", 0.0, 0.0, 10.0), square(&mut e, "P", 10.0, 0.0, 10.0));
    let fence = call(&mut e, json!({"cmd": "fenceOf", "id": a})).unwrap();
    let r = call(&mut e, json!({"cmd": "fencePreview", "fence": fence, "mode": "clip", "visible": []})).unwrap();
    assert_eq!((r["count"].as_u64(), r["cut"].as_u64()), (Some(1), Some(0)), "{r}");
    call(&mut e, json!({"cmd": "fenceDelete", "fence": fence, "mode": "clip", "visible": []})).unwrap();
    assert_eq!(ids(&call(&mut e, json!({"cmd": "all", "visible": []})).unwrap()), [b]);
}

/// T5.15, T5.16: adı yanındaki yazıda olan nokta (Netcad'den gelen çizim).
#[test]
fn points_named_by_the_text_beside() {
    let mut e = new();
    let bare = |x: f64, z: f64| json!({"kind": "point", "p": [x, 0, z]});
    add(&mut e, "KOT", bare(0.0, 920.5));
    add(&mut e, "KOT", bare(3.0, 921.5));
    text(&mut e, "KOT", 0.5, 0.3, "P1 920.50");
    text(&mut e, "KOT", 3.5, 0.3, "921.50");
    text(&mut e, "KOT", 50.0, 0.3, "P9");
    assert_eq!(call(&mut e, json!({"cmd": "named", "name": "p1"})).unwrap(), json!([0.0, 0.0, 920.5]));
    // yanında nokta olmayan yazı ve kot yazısı ad değildir
    assert!(
        call(&mut e, json!({"cmd": "named", "name": "P9"})).is_err() && call(&mut e, json!({"cmd": "named", "name": "921.50"})).is_err()
    );
}

/// Nokta grubunun kuralı: numara aralığı, numaranın sondaki sayısına bakar.
#[test]
fn point_numbers_have_a_range() {
    let mut e = new();
    for name in ["P9", "P10", "P25", "B-30", "RS", "26A"] {
        add(&mut e, "N", json!({ "kind": "point", "p": [1, 2, 3], "name": name }));
    }
    let mut ask = |text: &str| {
        let q = pegax_edit::Query::parse(text).unwrap();
        let ids = e.ask(&q, &Default::default(), &[]).unwrap();
        ids.iter().map(|i| e.entity(*i).unwrap().s[0].clone().unwrap()).collect::<Vec<_>>()
    };
    assert_eq!(ask("no arasında 10 30"), ["P10", "P25", "B-30"]);
    assert_eq!(ask("tür = nokta ve no < 10"), ["P9"]);
    assert_eq!(ask("no = P25"), ["P25"]);
}
