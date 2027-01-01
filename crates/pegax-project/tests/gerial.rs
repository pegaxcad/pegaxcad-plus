//! Geri alma ve bağımlılık (şartname Bölüm 17): türetilmiş sonuçlar her adımda sıfırdan hesaplananın aynısıdır.

use pegax_edit::{Editor, Request};
use pegax_project::Work;
use pegax_terrain::{Reference, Settings, Source, Terrain};
use serde_json::{json, Value};

fn call(w: &Work, v: Value) -> Result<Value, pegax_edit::Fault> {
    w.edit(serde_json::from_value::<Request>(v.clone()).unwrap_or_else(|x| panic!("{v}: {x}")))
}
fn ok(w: &Work, v: Value) -> Vec<u32> {
    let r = call(w, v.clone()).unwrap_or_else(|x| panic!("{v}: {x:?}"));
    r["added"].as_array().unwrap().iter().map(|v| v.as_u64().unwrap() as u32).collect()
}
/// splitmix64
struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn real(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// 60 noktalı arazi, 6 parsel ve bağlı etiketleri.
fn sample() -> (Work, Settings) {
    let (w, _) = Work::blank();
    let mut r = Random(1);
    let points: Vec<Value> =
        (0..60).map(|_| json!({"kind": "point", "p": [r.real(0.0, 200.0), r.real(0.0, 200.0), r.real(90.0, 110.0)]})).collect();
    ok(&w, json!({"cmd": "add", "layer": "NOKTA", "shapes": points}));
    for i in 0..6 {
        let x = 30.0 * i as f64;
        let id = ok(
            &w,
            json!({"cmd": "add", "layer": "PARSEL", "shapes": [{"kind": "path", "closed": true, "points": [[x,0,0,0],[x+25.0,0,0,0],[x+25.0,40,0,0],[x,40,0,0]]}]}),
        );
        ok(&w, json!({"cmd": "label", "ids": id, "area": true, "height": 2, "digits": 2, "layer": "ALAN", "linked": true}));
        ok(&w, json!({"cmd": "label", "ids": id, "area": false, "height": 1, "digits": 2, "layer": "BOY", "linked": true}));
    }
    let s = Settings {
        ground: Source::Points { layer: None },
        interval: Some(1.0),
        reference: Reference::Level { z: 100.0 },
        ..Default::default()
    };
    (w, s)
}
/// `editor()` kilidi deyimin sonuna dek tutulur; aynı deyimde ikinci kez alınmasın diye okumalar buradan.
fn at<T>(w: &Work, f: impl Fn(&Editor) -> T) -> T {
    f(&w.editor())
}
fn text(w: &Work, id: u32) -> String {
    at(w, |e| e.entity(id).unwrap().s[0].clone().unwrap())
}
/// Sonuçların bütün bitleri: rapor, hacim, ekran.
fn results(t: &Terrain, s: &Settings) -> (Value, Vec<u8>) {
    let mut r = serde_json::to_value(t.update(s)).unwrap();
    for k in ["overlayChanged", "sectionsChanged", "roadChanged"] {
        r.as_object_mut().unwrap().remove(k).unwrap();
    }
    (r, pegax_model::wire::encode(&t.overlay()))
}
fn scratch(e: &Editor, s: &Settings) -> (Value, Vec<u8>) {
    results(&Terrain::new(e.doc(), &mut pegax_model::tessellate(e.doc(), Default::default())), s)
}
/// Etiketlerin hepsi kaynağından yeniden üretilenin aynısı mı; sayısını verir.
fn labels(e: &Editor) -> usize {
    for (id, l) in e.links() {
        assert!(e.entity(l.source).is_ok(), "kaynağı silinmiş etiket {id}");
        assert_eq!(e.derived(id).as_ref(), e.entity(id).ok().as_ref(), "etiket {id}");
    }
    e.links().len()
}

/// T17.01
#[test]
fn a_thousand_commands_stay_consistent() {
    let (w, whole) = sample();
    // hacim ızgarası hep yüz binlerce hücredir (37 ms); 4000 hesapta küçük alan, her 50 adımda bir bütün arazi
    let small = Settings { boundary: vec![[98.0, 98.0], [101.0, 98.0], [101.0, 101.0], [98.0, 101.0]], ..whole.clone() };
    let of = |k: usize| if k.is_multiple_of(50) { &whole } else { &small };
    let mut r = Random(7);
    let mut seen = vec![(at(&w, Editor::revision), at(&w, |e| scratch(e, of(0))), at(&w, labels))];
    assert_eq!(seen[0].2, 30);
    let mut kinds = std::collections::BTreeSet::new();
    let mut tried = 0;
    while seen.len() <= 1000 {
        tried += 1;
        assert!(tried < 5000);
        let (shapes, points, texts) = {
            let e = w.editor();
            let of = |k: &[pegax_model::Kind]| {
                e.doc().entities.iter().filter(|x| !x.is_hidden() && k.contains(&x.kind())).map(|x| x.id()).collect::<Vec<_>>()
            };
            use pegax_model::Kind::*;
            (of(&[LwPolyline, Line, Polyline]), of(&[Point]), of(&[Text]))
        };
        let mut one = |v: &Vec<u32>| if v.is_empty() { 0 } else { v[r.below(v.len())] };
        let (shape, point, text) = (one(&shapes), one(&points), one(&texts));
        let (x, y, k) = (r.real(-5.0, 5.0), r.real(-5.0, 5.0), r.below(4));
        let what = r.below(16);
        let v = match what {
            0 | 1 => json!({"cmd": "vertex", "id": shape, "index": k, "to": [30.0 * k as f64 + x, 20.0 + 4.0 * y, 0]}),
            2 | 3 => json!({"cmd": "vertex", "id": point, "index": 0, "to": [100.0 + 20.0 * x, 100.0 + 20.0 * y, 100.0 + x]}),
            4 => json!({"cmd": "move", "ids": [shape], "d": [x, y], "copy": false}),
            5 => json!({"cmd": "move", "ids": [text], "d": [x, y], "copy": false}),
            6 => json!({"cmd": "move", "ids": [shape, text, point], "d": [x, y], "copy": k == 0}),
            7 => json!({"cmd": "rotate", "ids": [shape], "c": [50, 50], "deg": 40.0 * x, "copy": false}),
            8 => json!({"cmd": "scale", "ids": [shape, text], "c": [50, 50], "k": 1.0 + x / 50.0, "copy": false}),
            9 => json!({"cmd": "insertVertex", "id": shape, "x": 30.0 * k as f64 + 12.0, "y": 0}),
            10 => json!({"cmd": "vertex", "id": shape, "index": k, "to": null}),
            11 => json!({"cmd": "delete", "ids": [if k == 0 { shape } else { point }]}),
            12 => {
                json!({"cmd": "add", "layer": "NOKTA", "shapes": [{"kind": "point", "p": [100.0 + 19.0 * x, 100.0 + 19.0 * y, 100.0 + y]}]})
            }
            13 => json!({"cmd": "label", "ids": [shape], "area": k > 1, "height": 1, "digits": 3, "layer": "BOY", "linked": true}),
            14 => {
                json!({"cmd": "add", "layer": "PARSEL", "shapes": [{"kind": "path", "closed": true, "points": [[x,y,0,0],[x+30.0,y,0,0.2],[x+30.0,y+20.0,0,0],[x,y+20.0,0,0]]}]})
            }
            _ => match k {
                0 => json!({"cmd": "fillet", "a": shape, "pa": [0, 0], "b": shape, "pb": [0, 0], "r": 1}),
                1 => json!({"cmd": "explode", "ids": [shape]}),
                2 => json!({"cmd": "mirror", "ids": [shape, text], "a": [0, 0], "b": [1, x], "copy": false}),
                _ => json!({"cmd": "bend", "id": shape, "index": 0, "arc": x > 0.0}),
            },
        };
        let before = at(&w, Editor::revision);
        if call(&w, v).is_err() {
            assert_eq!(at(&w, Editor::revision), before, "yapılamayan komut adım bırakmaz");
            continue;
        }
        if at(&w, Editor::revision) == before {
            continue;
        }
        kinds.insert(what);
        let n = at(&w, labels);
        let got = results(w.current_terrain(), of(seen.len()));
        assert!(
            got == at(&w, |e| scratch(e, of(seen.len()))),
            "{}. komut ({what}) sonrası arazi sıfırdan hesaplananla aynı değil",
            seen.len()
        );
        seen.push((at(&w, Editor::revision), got, n));
    }
    assert_eq!(kinds.len(), 16, "her komut türü denenmeli: {kinds:?}");
    // geri al, yinele: her adımda aynı bitler
    let check = |k: usize| {
        let (rev, got, n) = &seen[k];
        assert_eq!((at(&w, Editor::revision), at(&w, labels)), (*rev, *n), "{k}. adım");
        assert!(results(w.current_terrain(), of(k)) == *got, "{k}. adımın arazisi");
    };
    for k in (0..1000).rev() {
        call(&w, json!({"cmd": "undo"})).unwrap();
        check(k);
    }
    for k in 1..=1000 {
        call(&w, json!({"cmd": "redo"})).unwrap();
        check(k);
    }
    println!("T17.01: 1000 komut + 1000 geri al + 1000 yinele; {tried} deneme, sonda {} bağlı etiket", seen[1000].2);
}

/// T17.03: hesap sayacı.
#[test]
fn only_the_affected_chain_runs() {
    let (w, s) = sample();
    w.current_terrain().update(&s);
    let delta = |f: &dyn Fn()| {
        let before = w.terrain().runs();
        f();
        w.current_terrain().update(&s);
        w.terrain().runs().iter().zip(before).filter(|(a, b)| a.1 != b.1).map(|(a, b)| (a.0, a.1 - b.1)).collect::<Vec<_>>()
    };
    let point = w.editor().doc().entities.iter().find(|e| e.kind() == pegax_model::Kind::Point).unwrap().id();
    let moved = delta(&|| drop(ok(&w, json!({"cmd": "vertex", "id": point, "index": 0, "to": [101, 99, 104]}))));
    println!("T17.03: nokta taşınınca {moved:?}");
    assert!(moved.iter().all(|m| m.1 == 1), "her düğüm bir kez: {moved:?}");
    assert!(["zemin", "hacim", "eşyükselti", "ekran"].iter().all(|n| moved.iter().any(|m| m.0 == *n)));
    // yalnız kot: hacim, kesit; yüzey kurulmaz
    let mut t = s.clone();
    t.reference = Reference::Level { z: 101.0 };
    let before = w.terrain().runs();
    w.terrain().update(&t);
    let ran: Vec<&str> = w.terrain().runs().iter().zip(before).filter(|(a, b)| a.1 != b.1).map(|(a, _)| a.0).collect();
    println!("T17.03: karşılaştırma kotu değişince {ran:?}");
    assert!(ran.contains(&"hacim") && !ran.contains(&"zemin") && !ran.contains(&"eşyükselti") && !ran.contains(&"ekran"), "{ran:?}");
}

/// T17.03: taşınan noktanın çevresi dışındaki hacim hücreleri yeniden hesaplanmaz, sonuç baştan hesaplananla bit bit aynıdır.
#[test]
fn only_the_affected_cells_run() {
    let (w, _) = Work::blank();
    let mut shapes = vec![];
    for k in 0..900 {
        let (i, j) = ((k % 30) as f64, (k / 30) as f64);
        // sınır düzgün, içi dağınık
        let edge = [0.0, 29.0].contains(&i) || [0.0, 29.0].contains(&j);
        let d = if edge { 0.0 } else { 3.0 };
        let q =
            [i * 10.0 + d * (k as f64 * 1.7).sin(), j * 10.0 + d * (k as f64 * 2.3).cos(), 100.0 + 5.0 * (i / 4.0).sin() * (j / 5.0).cos()];
        shapes.push(json!({"kind": "point", "p": q}));
    }
    let ids = ok(&w, json!({"cmd": "add", "layer": "Z", "shapes": shapes}));
    let source =
        |w: &Work| w.current_terrain().choices().iter().find(|c| matches!(c.source, pegax_terrain::Source::Points { .. })).unwrap().source;
    let s = Settings { ground: source(&w), reference: Reference::Level { z: 100.0 }, ..Default::default() };
    w.current_terrain().update(&s);
    let [first, total] = w.terrain().volume_cells().unwrap();
    assert_eq!(first, total);
    let at = |k: usize| shapes[k]["p"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    let moved = at(15 * 30 + 15);
    ok(&w, json!({"cmd": "vertex", "id": ids[15 * 30 + 15], "index": 0, "to": [moved[0] + 1.0, moved[1] - 2.0, moved[2] + 3.0]}));
    let after = w.current_terrain().update(&s);
    let [counted, all] = w.terrain().volume_cells().unwrap();
    println!("T17.03: {all} hacim hücresinin {counted} tanesi yeniden hesaplandı");
    assert!(counted > 0 && counted * 50 < all, "{counted} / {all}");
    // aynı çizimin sıfırdan hesabı
    let fresh = w.current_terrain();
    fresh.update(&Settings { reference: Reference::None, ..s.clone() });
    let again = fresh.update(&s);
    assert_eq!(w.terrain().volume_cells().unwrap()[0], total);
    assert_eq!(serde_json::to_value(&after).unwrap()["volume"], serde_json::to_value(&again).unwrap()["volume"]);
}

/// T17.05
#[test]
fn two_openings_give_the_same_bits() {
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/REVIZYON_1000_3-SON.dxf");
    let run = || {
        let (w, bytes) = Work::open(file.clone()).unwrap();
        let ground = w.current_terrain().choices()[0].source;
        let s = Settings {
            ground,
            breaklines: true,
            reference: Reference::Level { z: 900.0 },
            quality: true,
            show_triangles: true,
            ..Default::default()
        };
        (bytes, results(w.terrain(), &s))
    };
    let (a, b) = (run(), run());
    assert!(!a.1 .0["volume"].is_null());
    assert!(a == b);
}

/// T17.06 ve kural 1, 2, 6.
#[test]
fn a_label_keeps_its_place_and_follows_its_source() {
    let (w, _) = Work::blank();
    let p = ok(
        &w,
        json!({"cmd": "add", "layer": "P", "shapes": [{"kind": "path", "closed": true, "points": [[0,0,0,0],[10,0,0,0],[10,10,0,0],[0,10,0,0]]}]}),
    )[0];
    let l = ok(&w, json!({"cmd": "label", "ids": [p], "area": true, "height": 1, "digits": 2, "layer": "A", "linked": true}))[0];
    let text = |id: u32| text(&w, id);
    let the = || at(&w, |e| *e.links().keys().next().unwrap());
    let place = |id: u32| at(&w, |e| e.entity(id).unwrap().f[7..9].to_vec());
    assert_eq!((text(l), place(l)), ("100.00 m²".into(), vec![5.0, 5.0]));
    // elle taşı, sonra kaynağın köşesini oynat: yeni alan, eski yer
    ok(&w, json!({"cmd": "move", "ids": [l], "d": [20, 1], "copy": false}));
    let source = |w: &Work| at(w, |e| e.links().values().next().unwrap().source);
    let p = source(&w);
    ok(&w, json!({"cmd": "vertex", "id": p, "index": 2, "to": [20, 10, 0]}));
    assert_eq!((text(the()), place(the())), ("150.00 m²".into(), vec![25.0, 6.0]));
    // tek adımda geri gelir
    call(&w, json!({"cmd": "undo"})).unwrap();
    assert_eq!((text(the()), place(the())), ("100.00 m²".into(), vec![25.0, 6.0]));
    call(&w, json!({"cmd": "redo"})).unwrap();
    // yazısı elle değişmez; bağı koparılınca değişir ve artık izlemez
    let id = the();
    assert_eq!(call(&w, json!({"cmd": "props", "ids": [id], "text": "elle"})).unwrap_err(), pegax_edit::Fault::Derived);
    // proje taşır
    let c = w.origin().changes;
    let (o, _) = Work::blank();
    o.editor().restore(&c, true);
    assert_eq!(o.origin().changes, c);
    ok(&o, json!({"cmd": "vertex", "id": source(&o), "index": 2, "to": [10, 10, 0]}));
    assert_eq!(at(&o, |e| e.links().keys().map(|i| e.entity(*i).unwrap().s[0].clone().unwrap()).collect::<Vec<_>>()), ["100.00 m²"]);
    // kaynak patlatılınca bağ kopar ve söylenir
    let r = call(&o, json!({"cmd": "explode", "ids": [source(&o)]})).unwrap();
    assert_eq!((r["broken"].as_u64(), r["linked"].as_u64()), (Some(1), Some(0)));
    let id = ok(&w, json!({"cmd": "props", "ids": [id], "text": "elle", "unlink": true}))[0];
    // bağın kopması da geri alınabilir; aynı yazıyla da kopar
    let count = || at(&w, |e| e.links().len());
    assert_eq!(count(), 0);
    ok(&w, json!({"cmd": "undo"}));
    assert_eq!(count(), 1);
    ok(&w, json!({"cmd": "redo"}));
    assert_eq!(count(), 0);
    let left =
        at(&w, |e| e.doc().entities.iter().filter(|e| !e.is_hidden() && e.kind() == pegax_model::Kind::LwPolyline).last().unwrap().id());
    ok(&w, json!({"cmd": "move", "ids": [left], "d": [5, 5], "copy": false}));
    assert_eq!((text(id), at(&w, |e| e.links().len())), ("elle".into(), 0));
}

/// Kural 7 ve 8: birleştirme, geçmiş ve listeden dönüş.
#[test]
fn history_lists_merges_and_returns() {
    let (w, _) = Work::blank();
    let circle = |x: f64| json!({"cmd": "add", "layer": "0", "shapes": [{"kind": "circle", "c": [x, 0], "r": 1}]});
    let a = ok(&w, circle(0.0));
    let start = at(&w, Editor::revision);
    let b = ok(&w, circle(5.0))[0];
    let b = ok(&w, json!({"cmd": "move", "ids": [b], "d": [0, 3], "copy": false}))[0];
    ok(&w, json!({"cmd": "layer", "name": "0", "color": 255}));
    ok(&w, json!({"cmd": "layer", "name": "0", "color": 65280}));
    ok(&w, json!({"cmd": "delete", "ids": a}));
    let (end, changes) = (at(&w, Editor::revision), format!("{:?}", w.origin().changes));
    let counts = at(&w, Editor::counts);
    call(&w, json!({"cmd": "merge", "from": start, "done": {"cmd": "macro", "count": 5, "value": null, "name": "Deneme"}})).unwrap();
    let h = call(&w, json!({"cmd": "history"})).unwrap();
    assert_eq!((h["at"].as_u64(), h["steps"].as_array().unwrap().len(), h["steps"][1]["name"].as_str()), (Some(2), 2, Some("Deneme")));
    let same = |c: &str| (at(&w, Editor::revision), format!("{:?}", w.origin().changes)) == (end, c.to_owned());
    assert!(same(&changes));
    let alive = || at(&w, |e| e.doc().entities.iter().filter(|e| !e.is_hidden()).map(|e| e.id()).collect::<Vec<_>>());
    call(&w, json!({"cmd": "undo"})).unwrap();
    assert_eq!((alive(), at(&w, Editor::revision), at(&w, |e| e.doc().layers[0].color)), (a.clone(), start, -1));
    call(&w, json!({"cmd": "goto", "revision": 0})).unwrap();
    assert!(alive().is_empty());
    call(&w, json!({"cmd": "goto", "revision": end})).unwrap();
    assert!(same(&changes) && alive() == [b] && at(&w, Editor::counts) == counts);
    // özet: ötele, 2,50 m
    ok(&w, json!({"cmd": "offset", "id": b, "distance": 2.5, "side": [100, 0]}));
    let h = call(&w, json!({"cmd": "history"})).unwrap();
    assert_eq!(h["steps"][2]["cmd"], "offset");
    assert_eq!((h["steps"][2]["count"].as_u64(), h["steps"][2]["value"].as_f64()), (Some(1), Some(2.5)));
}

/// Sağ tık menüsünün işleri: katman adı ve birleştirme, benzeri, süzme, pano.
#[test]
fn menu_requests() {
    let (w, _) = Work::blank();
    let ids = ok(
        &w,
        json!({"cmd": "add", "layer": "A", "shapes": [{"kind": "circle", "c": [5, 5], "r": 1}, {"kind": "circle", "c": [9, 5], "r": 2}, {"kind": "point", "p": [4, 4, 0]}]}),
    );
    ok(&w, json!({"cmd": "add", "layer": "B", "shapes": [{"kind": "circle", "c": [0, 0], "r": 1}]}));
    let list = |v: Value| call(&w, v).unwrap();
    assert_eq!(list(json!({"cmd": "similar", "ids": [ids[0]], "visible": []})), json!(ids[..2]));
    assert_eq!(list(json!({"cmd": "narrow", "ids": ids, "kind": "Point"})), json!([ids[2]]));
    assert_eq!(list(json!({"cmd": "query", "kind": "Circle", "layer": "b", "color": null, "visible": []})).as_array().unwrap().len(), 1);
    ok(&w, json!({"cmd": "renameLayer", "name": "A", "to": "YENİ"}));
    assert_eq!(call(&w, json!({"cmd": "renameLayer", "name": "YENİ", "to": "b"})).unwrap_err(), pegax_edit::Fault::Taken);
    assert_eq!(at(&w, |e| e.entity(ids[0]).unwrap().layer).as_deref(), Some("YENİ"));
    let (o, _) = Work::blank();
    o.editor().restore(&w.origin().changes, true);
    assert_eq!(o.origin().layers, w.origin().layers);
    call(&w, json!({"cmd": "undo"})).unwrap();
    assert_eq!(at(&w, |e| e.entity(ids[0]).unwrap().layer).as_deref(), Some("A"));
    ok(&w, json!({"cmd": "mergeLayer", "name": "A", "to": "B"}));
    assert_eq!(list(json!({"cmd": "query", "layer": "B", "visible": []})).as_array().unwrap().len(), 4);
    // yapıştırma: kutunun sol alt köşesi (4, 4) verilen yere gelir
    let on_b: Vec<u32> = serde_json::from_value(list(json!({"cmd": "query", "layer": "B", "kind": "Point", "visible": []}))).unwrap();
    let all: Vec<u32> = serde_json::from_value(list(json!({"cmd": "all", "visible": []}))).unwrap();
    let near: Vec<u32> = all.into_iter().filter(|i| at(&w, |e| e.entity(*i).unwrap().f[0]) > 0.0).collect();
    assert_eq!((list(json!({"cmd": "clip", "ids": near})), on_b.len()), (json!(3), 1));
    let made = ok(&w, json!({"cmd": "paste", "at": [100, 200]}));
    let put: Vec<Vec<f64>> = made.iter().map(|i| at(&w, |e| e.entity(*i).unwrap().f[..2].to_vec())).collect();
    // dairelerin kutusu (4, 3) köşesinden başlar: 9 − 2 = 7, 5 − 2 = 3
    assert_eq!(put.iter().find(|p| p[0] == 100.0), Some(&vec![100.0, 201.0]));
    // dizi tek adımdır
    let before = at(&w, |e| e.history().1);
    assert_eq!(ok(&w, json!({"cmd": "array", "ids": [made[0]], "rows": 2, "columns": 3, "d": [10, 20]})).len(), 5);
    assert_eq!(at(&w, |e| e.history().1), before + 1);
}

/// Yarıda bırakılan hesap: yeni istek gelince eskisi sonuç vermez, sonraki hesap sıfırdan yapılanın aynısıdır.
#[test]
fn a_newer_request_stops_the_older() {
    let (w, s) = sample();
    let t = w.current_terrain();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let (mut stopped, mut n) = (0, 0);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                t.interrupt();
                std::thread::yield_now();
            }
        });
        while stopped < 20 && n < 2000 {
            n += 1;
            let s = Settings { interval: Some(0.5 + (n % 7) as f64 * 0.1), ..s.clone() };
            stopped += t.update_latest(&s).is_none() as usize;
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    println!("T17.04: {n} hesaptan {stopped} tanesi yarıda bırakıldı");
    assert!(stopped > 0);
    assert!(results(t, &s) == scratch(&w.editor(), &s));
}
