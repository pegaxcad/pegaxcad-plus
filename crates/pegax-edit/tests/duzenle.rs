//! Komutların sonucu kapalı formüllerle; geri alma ve ekran farkı, çizimi baştan üretmekle karşılaştırılır.

use pegax_edit::{blank, transform, Editor, Request};
use pegax_geom::Affine;
use pegax_model::tessellate::Options;
use pegax_model::{Document, Drawing, Entity, Kind};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::f64::consts::PI;
use std::hash::{Hash, Hasher};

fn call(e: &mut Editor, v: Value) -> Result<Value, pegax_edit::Fault> {
    e.call(serde_json::from_value::<Request>(v.clone()).unwrap_or_else(|x| panic!("{v}: {x}")))
}
fn ok(e: &mut Editor, v: Value) -> Vec<u32> {
    let r = call(e, v.clone()).unwrap_or_else(|x| panic!("{v}: {x:?}"));
    r["added"].as_array().map(|a| a.iter().map(|v| v.as_u64().unwrap() as u32).collect()).unwrap_or_default()
}
fn new() -> Editor {
    Editor::new(blank()).0
}
fn add(e: &mut Editor, shape: Value) -> u32 {
    ok(e, json!({"cmd": "add", "shapes": [shape]}))[0]
}
fn line(e: &mut Editor, a: [f64; 2], b: [f64; 2]) -> u32 {
    add(e, json!({"kind": "path", "points": [[a[0], a[1], 0, 0], [b[0], b[1], 0, 0]]}))
}
fn alive(e: &Editor) -> Vec<Entity> {
    e.doc().entities.iter().filter(|x| !x.is_hidden()).map(|x| Entity::of(e.doc(), &x)).collect()
}
fn close(a: &[f64], b: &[f64]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-9 || a.is_nan() && b.is_nan()), "{a:?}\n{b:?}");
}

/// Dik köşeye r = 2: teğet noktaları köşeden 2 birim, merkez (2, 2).
#[test]
fn fillet_square_corner() {
    let mut e = new();
    let a = line(&mut e, [0.0, 0.0], [10.0, 0.0]);
    let b = line(&mut e, [0.0, 8.0], [0.0, 0.0]);
    ok(&mut e, json!({"cmd": "fillet", "a": a, "pa": [5, 0], "b": b, "pb": [0, 5], "r": 2}));
    let v = alive(&e);
    close(&v[0].f, &[2.0, 0.0, 0.0, 10.0, 0.0, 0.0]);
    close(&v[1].f, &[0.0, 8.0, 0.0, 0.0, 2.0, 0.0]);
    close(&v[2].f, &[2.0, 2.0, 0.0, 2.0, 180.0, 270.0]);
    // 0 yarıçap: kesişmeyen iki çizgi köşede birleşir
    let mut e = new();
    let a = line(&mut e, [1.0, 0.0], [10.0, 0.0]);
    let b = line(&mut e, [0.0, 8.0], [0.0, 3.0]);
    ok(&mut e, json!({"cmd": "fillet", "a": a, "pa": [5, 0], "b": b, "pb": [0, 5], "r": 0}));
    let v = alive(&e);
    close(&v[0].f, &[0.0, 0.0, 0.0, 10.0, 0.0, 0.0]);
    close(&v[1].f, &[0.0, 8.0, 0.0, 0.0, 0.0, 0.0]);
}

/// Köşeleri yuvarlatılmış dikdörtgen: alan = ab − (4 − π)r², çevre = 2(a + b) − (8 − 2π)r.
#[test]
fn fillet_polyline_area() {
    let mut e = new();
    let p = add(&mut e, json!({"kind": "path", "closed": true, "points": [[0,0,5,0],[20,0,5,0],[20,10,5,0],[0,10,5,0]]}));
    let p = ok(&mut e, json!({"cmd": "fillet", "a": p, "pa": [0, 0], "b": p, "pb": [0, 0], "r": 3}))[0];
    let i = call(&mut e, json!({"cmd": "info", "ids": [p]})).unwrap();
    assert!((i["area"].as_f64().unwrap() - (200.0 - (4.0 - PI) * 9.0)).abs() < 1e-9);
    assert!((i["length"].as_f64().unwrap() - (60.0 - (8.0 - 2.0 * PI) * 3.0)).abs() < 1e-9);
    // içe öteleme: (a − 2d)(b − 2d) − (4 − π)(r − d)²; yarıçaptan büyük ötelemede yaylar kaybolur
    for d in [1.0f64, 4.0] {
        let q = ok(&mut e, json!({"cmd": "offset", "id": p, "distance": d, "side": [10, 5]}))[0];
        let a = call(&mut e, json!({"cmd": "info", "ids": [q]})).unwrap()["area"].as_f64().unwrap();
        let r: f64 = (3.0 - d).max(0.0);
        assert!((a - ((20.0 - 2.0 * d) * (10.0 - 2.0 * d) - (4.0 - PI) * r * r)).abs() < 1e-9, "{d}: {a}");
    }
    // dışa öteleme: A + çevre·d + π d²
    let q = ok(&mut e, json!({"cmd": "offset", "id": p, "distance": 2, "side": [30, 5]}))[0];
    let a = call(&mut e, json!({"cmd": "info", "ids": [q]})).unwrap()["area"].as_f64().unwrap();
    let (a0, l0) = (200.0 - (4.0 - PI) * 9.0, 60.0 - (8.0 - 2.0 * PI) * 3.0);
    assert!((a - (a0 + 2.0 * l0 + 4.0 * PI)).abs() < 1e-9);
    assert!(call(&mut e, json!({"cmd": "offset", "id": p, "distance": 5.5, "side": [10, 5]})).is_err());
}

/// İçeride kısa kalan kenar atılır, komşuları kesişir: 1 birimlik çentiği olan kenar 2 birim ötelenir.
#[test]
fn offset_drops_short_edges() {
    let mut e = new();
    let p = add(&mut e, json!({"kind": "path", "points": [[0,0,0,0],[10,0,0,0],[11,1,0,0],[11,10,0,0]]}));
    let q = ok(&mut e, json!({"cmd": "offset", "id": p, "distance": 4, "side": [0, 9]}))[0];
    close(&e.entity(q).unwrap().f, &[0.0, 0.0, 4.0, 0.0, 7.0, 4.0, 0.0, 7.0, 10.0, 0.0]);
}

/// Çemberi iki dik çizgi arasında budar; doğruyu çembere uzatır. Yerler Pisagor'dan.
#[test]
fn trim_and_extend() {
    let mut e = new();
    let c = add(&mut e, json!({"kind": "circle", "c": [0, 0], "r": 5}));
    line(&mut e, [3.0, -9.0], [3.0, 9.0]);
    let a = ok(&mut e, json!({"cmd": "trim", "id": c, "x": 5, "y": 0, "visible": []}))[0];
    let x = e.entity(a).unwrap();
    let deg = 4.0f64.atan2(3.0).to_degrees();
    assert_eq!(x.kind, Kind::Arc);
    close(&x.f, &[0.0, 0.0, 0.0, 5.0, deg, 360.0 - deg]);
    let l = line(&mut e, [-1.0, 4.0], [0.0, 4.0]);
    let l = ok(&mut e, json!({"cmd": "extend", "id": l, "x": -0.9, "y": 4, "visible": []}))[0];
    close(&e.entity(l).unwrap().f, &[-3.0, 4.0, 0.0, 0.0, 4.0, 0.0]);
    // ortası budanan çizgi ikiye ayrılır, kot kendi eğiminde kalır
    let mut e = new();
    let l = add(&mut e, json!({"kind": "path", "points": [[0,0,100,0],[10,0,110,0]]}));
    line(&mut e, [4.0, -1.0], [4.0, 1.0]);
    line(&mut e, [7.0, 0.0], [7.0, 1.0]);
    let parts = ok(&mut e, json!({"cmd": "trim", "id": l, "x": 5, "y": 0, "visible": []}));
    close(&e.entity(parts[0]).unwrap().f, &[0.0, 0.0, 100.0, 4.0, 0.0, 104.0]);
    close(&e.entity(parts[1]).unwrap().f, &[7.0, 0.0, 107.0, 10.0, 0.0, 110.0]);
    let alone = line(&mut e, [100.0, 100.0], [110.0, 100.0]);
    assert!(call(&mut e, json!({"cmd": "trim", "id": alone, "x": 105, "y": 100, "visible": []})).is_err());
}

#[test]
fn join_explode_split() {
    let mut e = new();
    let a = line(&mut e, [0.0, 0.0], [10.0, 0.0]);
    let b = line(&mut e, [10.0, 10.0], [10.0, 0.0]);
    let c = add(&mut e, json!({"kind": "arc", "a": [10, 10], "b": [5, 15], "c": [0, 10]}));
    let d = line(&mut e, [0.0, 10.0], [0.0, 0.0]);
    let j = ok(&mut e, json!({"cmd": "join", "ids": [a, b, c, d]}));
    assert_eq!(j.len(), 1);
    let i = call(&mut e, json!({"cmd": "info", "ids": j})).unwrap();
    assert!((i["area"].as_f64().unwrap() - (100.0 + PI * 25.0 / 2.0)).abs() < 1e-9);
    let p = ok(&mut e, json!({"cmd": "explode", "ids": j}));
    let kinds: Vec<Kind> = p.iter().map(|i| e.entity(*i).unwrap().kind).collect();
    assert_eq!(kinds.iter().filter(|k| **k == Kind::Line).count(), 3);
    let arc = p.iter().map(|i| e.entity(*i).unwrap()).find(|x| x.kind == Kind::Arc).unwrap();
    close(&arc.f, &[5.0, 10.0, 0.0, 5.0, 0.0, 180.0]);
    let l = line(&mut e, [50.0, 0.0], [60.0, 0.0]);
    let s = ok(&mut e, json!({"cmd": "split", "id": l, "x": 53, "y": 1}));
    close(&e.entity(s[0]).unwrap().f, &[50.0, 0.0, 0.0, 53.0, 0.0, 0.0]);
    close(&e.entity(s[1]).unwrap().f, &[53.0, 0.0, 0.0, 60.0, 0.0, 0.0]);
}

#[test]
fn snapping() {
    let mut e = new();
    line(&mut e, [0.0, 0.0], [10.0, 10.0]);
    line(&mut e, [0.0, 6.0], [6.0, 0.0]);
    add(&mut e, json!({"kind": "circle", "c": [30, 0], "r": 5, "z": 7}));
    let mut at = |x: f64, y: f64, from: Value| {
        let s = call(&mut e, json!({"cmd": "snap", "x": x, "y": y, "max": 0.5, "from": from, "visible": []})).unwrap();
        (
            s["kind"].as_str().unwrap_or("").to_owned(),
            s["x"].as_f64().unwrap_or(0.0),
            s["y"].as_f64().unwrap_or(0.0),
            s["z"].as_f64().unwrap_or(0.0),
        )
    };
    let is = |a: (String, f64, f64, f64), k: &str, x: f64, y: f64, z: f64| {
        assert!(a.0 == k && (a.1 - x).abs() < 1e-9 && (a.2 - y).abs() < 1e-9 && a.3 == z, "{k}: {a:?}")
    };
    is(at(0.1, 0.2, Value::Null), "end", 0.0, 0.0, 0.0);
    is(at(5.1, 5.0, Value::Null), "mid", 5.0, 5.0, 0.0);
    is(at(3.1, 3.1, Value::Null), "intersection", 3.0, 3.0, 0.0);
    is(at(30.2, 0.1, Value::Null), "center", 30.0, 0.0, 7.0);
    is(at(30.2, 5.1, Value::Null), "quadrant", 30.0, 5.0, 7.0);
    is(at(8.1, 7.9, json!([16, 0])), "perpendicular", 8.0, 8.0, 0.0);
    is(at(7.0, 7.2, Value::Null), "nearest", 7.1, 7.1, 0.0);
    assert_eq!(at(20.0, 20.0, Value::Null).0, "");
}

#[test]
fn windows_and_groups() {
    let mut e = new();
    let a = line(&mut e, [0.0, 0.0], [10.0, 0.0]);
    let b = line(&mut e, [2.0, 1.0], [4.0, 1.0]);
    let mut w = |c: bool| call(&mut e, json!({"cmd": "window", "a": [5, 2], "b": [1, -1], "crossing": c, "visible": []})).unwrap();
    assert_eq!(w(false), json!([b]));
    assert_eq!(w(true), json!([a, b]));
    // pencereyi hiç köşesi içeride olmadan kesen çizgi
    let c = line(&mut e, [100.0, 0.0], [110.0, 10.0]);
    let r = call(&mut e, json!({"cmd": "window", "a": [104, 4], "b": [106, 6], "crossing": true, "visible": []})).unwrap();
    assert_eq!(r, json!([c]));
    assert_eq!(call(&mut e, json!({"cmd": "pick", "x": 3, "y": 0.8, "max": 0.5, "visible": []})).unwrap(), json!(b));
    assert_eq!(call(&mut e, json!({"cmd": "pick", "x": 3, "y": 0.8, "max": 0.5, "visible": [false]})).unwrap(), Value::Null);
}

fn open(name: &str) -> Document {
    let p = format!("{}/../../testdata/{name}", env!("CARGO_MANIFEST_DIR"));
    pegax_io::read_file(std::path::Path::new(&p)).unwrap()
}

/// Hızlı özet: on milyonlarca parça.
struct Mix(u64);
impl Hasher for Mix {
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|b| self.write_u64(*b as u64));
    }
    fn write_i64(&mut self, v: i64) {
        self.write_u64(v as u64);
    }
    fn write_u64(&mut self, v: u64) {
        self.0 = (self.0 ^ v).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

/// Parçaların sayısı ve sıradan bağımsız özeti (cm'ye yuvarlı mutlak koordinat); `hidden` atılır. Yazılar ayrı sayılır.
fn pieces(list: &[(&Drawing, Option<pegax_edit::Hidden>)]) -> ([usize; 2], u64) {
    let (mut n, mut sum) = ([0, 0], 0u64);
    let mut add = |k: usize, v: &dyn Fn(&mut Mix)| {
        let mut h = Mix(0);
        v(&mut h);
        n[k] += 1;
        sum = sum.wrapping_add(h.finish());
    };
    for (d, h) in list {
        let h = h.clone().unwrap_or_default();
        let mut gone = vec![false; d.segment_count()];
        h.segments.iter().for_each(|r| gone[r[0] as usize..(r[0] + r[1]) as usize].fill(true));
        let (texts, points): (HashSet<u32>, HashSet<u32>) = (h.texts.iter().copied().collect(), h.points.iter().copied().collect());
        let q = |v: f64| (v * 100.0).round() as i64;
        let p = |x: f32, y: f32| (q(x as f64 + d.origin[0]), q(y as f64 + d.origin[1]));
        for b in &d.buckets {
            for (i, s) in b.segs.iter().enumerate() {
                if !gone[b.first as usize + i] {
                    add(0, &|h| (p(s[0], s[1]), p(s[2], s[3])).hash(h));
                }
            }
        }
        for (i, t) in d.texts.iter().enumerate() {
            if !texts.contains(&(i as u32)) {
                add(1, &|h| (q(t.x), q(t.y), &t.text, &d.layers[t.layer as usize].name).hash(h));
            }
        }
        for i in 0..d.points.layer.len() {
            if !points.contains(&(i as u32)) {
                let k = &d.points;
                add(0, &|h| ((q(k.xy[i][0]), q(k.xy[i][1])), &k.name[i]).hash(h));
            }
        }
    }
    (n, sum)
}

/// Ekrandaki çizimin seçenekleri: donuk katmandaki blok içeriği de çizilmez.
const SCREEN: Options = Options { line_types: true, by_index: false, deleted: false, clip: None, guides: true };

/// Gerçek çizimlerde: taşı, sil, aynala, geri al. Ekrandaki (gizlenen + eklenen) hal her adımda baştan üretilenle aynıdır.
#[test]
fn screen_matches_rebuild() {
    let names: Vec<_> = std::fs::read_dir(format!("{}/../../testdata", env!("CARGO_MANIFEST_DIR"))).unwrap().collect();
    let one = |n: std::io::Result<std::fs::DirEntry>| -> bool {
        let n = n.unwrap().file_name().into_string().unwrap();
        let ext = n.rsplit('.').next().unwrap().to_lowercase();
        if !matches!(ext.as_str(), "dxf" | "dwg" | "ncz") {
            return false;
        }
        let Ok(doc) = pegax_io::read_file(std::path::Path::new(&format!("{}/../../testdata/{n}", env!("CARGO_MANIFEST_DIR")))) else {
            return false;
        };
        let (mut e, d) = Editor::new(doc);
        let all: Vec<u32> = (0..e.doc().entities.len() as u32).filter(|i| !e.doc().entities.get(*i as usize).is_hidden()).collect();
        if all.len() < 3 {
            return false;
        }
        let third = |k: usize| all.iter().copied().skip(k).step_by(3).take(3000).collect::<Vec<_>>();
        let big = d.segment_count() > 1_000_000;
        let check = |e: &Editor, what: &str| {
            // çok büyük çizimde ara haller atlanır; son hal ve geri alınmış hal yine karşılaştırılır
            if big && !matches!(what, "aynalama" | "geri alma") {
                return;
            }
            let now = pegax_model::tessellate(e.doc(), SCREEN);
            let (a, b) = (pieces(&[(&d, Some(e.hidden())), (&e.additions(), None)]).0, pieces(&[(&now, None)]).0);
            // çizgi tipi yazılarının eşiği bütün çizime bakar: yazı sayısı azıcık ayrılabilir
            assert_eq!(a[0], b[0], "{n} {what}");
            // donuk katmanın sayısı, çözülmüş çizimdekidir
            let thawed = e.doc().layers.iter().any(|l| l.more.frozen).then(|| {
                let mut d = e.doc().clone();
                d.layers.iter_mut().for_each(|l| l.more.frozen = false);
                let all = vec![true; d.names().len()];
                d.entities.set_frozen(&all, false);
                pegax_model::tessellate(&d, SCREEN)
            });
            let counts: Vec<u32> = thawed.as_ref().unwrap_or(&now).layers.iter().map(|l| l.count).collect();
            assert_eq!(e.counts(), counts, "{n} {what}: katman sayıları");
        };
        let start = pieces(&[(&d, None)]);
        let _ = call(&mut e, json!({"cmd": "move", "ids": third(0), "d": [10, 5], "copy": false}));
        check(&e, "taşıma");
        ok(&mut e, json!({"cmd": "delete", "ids": third(1)}));
        check(&e, "silme");
        let _ = call(&mut e, json!({"cmd": "mirror", "ids": third(2), "a": [0, 0], "b": [1, 2], "copy": true}));
        check(&e, "aynalama");
        while e.undo() {}
        check(&e, "geri alma");
        assert_eq!(e.revision(), 0);
        assert!(e.changes().is_empty());
        assert_eq!(pieces(&[(&d, Some(e.hidden())), (&e.additions(), None)]), start, "{n}");
        while e.redo() {}
        check(&e, "yineleme");
        // projeye yazılan fark, yeniden açılan çizimde aynı hali verir
        let c: pegax_edit::Changes = serde_json::from_str(&serde_json::to_string(&e.changes()).unwrap()).unwrap();
        let (mut f, _) = Editor::new(open(&n));
        assert_eq!(f.restore(&c, true), 0);
        assert_eq!(
            pieces(&[(&pegax_model::tessellate(f.doc(), SCREEN), None)]),
            pieces(&[(&pegax_model::tessellate(e.doc(), SCREEN), None)]),
            "{n}: proje"
        );
        assert!(!f.undo());
        // NaN kendine eşit değildir: metinleri karşılaştırılır
        assert_eq!(format!("{:?}", f.changes()), format!("{c:?}"));
        true
    };
    // en çok dört çizim birlikte
    let list = std::sync::Mutex::new(names.into_iter());
    let tried: usize = std::thread::scope(|s| {
        let run = || {
            let mut k = 0;
            loop {
                let next = list.lock().unwrap().next();
                let Some(n) = next else { break };
                k += one(n) as usize;
            }
            k
        };
        let all: Vec<_> = (0..4).map(|_| s.spawn(run)).collect();
        all.into_iter().map(|h| h.join().unwrap()).sum()
    });
    assert!(tried >= 5, "{tried}");
}

/// Dönüştürülen nesnenin geometrisi, dönüştürülmüş geometridir: bütün türler, gerçek çizimlerden.
#[test]
fn transform_moves_geometry() {
    use pegax_edit::prims::{self, Prim};
    let maps = [
        ("öteleme", Affine::translate(100.0, -50.0)),
        ("döndürme", Affine::rotate(37.0).then(&Affine::scaling(1.5, 1.5))),
        ("aynalama", Affine::translate(3.0, 4.0).then(&Affine::rotate(25.0)).then(&Affine::scaling(-1.0, 1.0))),
    ];
    let mut seen = std::collections::BTreeMap::new();
    for n in ["sentetik.dxf", "sentetik.dwg", "sample_AC1032.dwg", "sentetik.NCZ"] {
        let p = format!("{}/../../testdata/{n}", env!("CARGO_MANIFEST_DIR"));
        if !std::path::Path::new(&p).exists() {
            continue;
        }
        let mut doc = open(n);
        for k in 0..doc.entities.len().min(4000) {
            let e = Entity::of(&doc, &doc.entities.get(k));
            for (name, t) in &maps {
                let mut x = e.clone();
                if !transform(&mut x, t) {
                    continue;
                }
                let id = doc.push(&x) as usize;
                let (a, b) = (prims::of(&doc, k), prims::of(&doc, id));
                assert_eq!(a.len(), b.len(), "{n} {k} {:?} {name}", e.kind);
                // yön ters dönebilir: her eğrinin üç noktası öteki kümede aranır
                let pts = |v: &[Prim], t: &Affine| {
                    let mut out = vec![];
                    for p in v {
                        match p {
                            Prim::Curve { el, .. } => {
                                let (p, q) = (el.at(0.0), el.at(1.0));
                                let m = el.at(0.5);
                                // tam çemberin başlangıcı dönüşümde kalmaz
                                if (p[0] - q[0]).hypot(p[1] - q[1]) > 1e-9 {
                                    out.extend([p, q, m]);
                                }
                            }
                            Prim::Node { p, .. } if !matches!(e.kind, Kind::Text | Kind::Attrib | Kind::MText) => out.push([p[0], p[1]]),
                            Prim::Area(a) => out.extend(a),
                            _ => {}
                        }
                    }
                    let mut s: Vec<_> = out.iter().map(|p| [t.x(p[0], p[1]), t.y(p[0], p[1])]).collect();
                    s.sort_by(|a, b| {
                        ((a[0] * 1e3).round(), (a[1] * 1e3).round()).partial_cmp(&((b[0] * 1e3).round(), (b[1] * 1e3).round())).unwrap()
                    });
                    s
                };
                let (a, b) = (pts(&a, t), pts(&b, &Affine::IDENTITY));
                let size = a.iter().flatten().fold(1.0f64, |m, v| m.max(v.abs()));
                let near = |p: &[f64; 2], q: &[f64; 2]| (p[0] - q[0]).abs().max((p[1] - q[1]).abs()) < 1e-8 * size;
                for p in &a {
                    assert!(b.iter().any(|q| near(p, q)), "{n} {k} {:?} {name}: {p:?} yok\n{e:?}\n{x:?}\n{b:?}", e.kind);
                }
                *seen.entry(format!("{:?}", e.kind)).or_insert(0) += 1;
            }
        }
    }
    for k in ["Line", "LwPolyline", "Polyline", "Circle", "Arc", "Text", "MText", "Insert", "Ellipse", "Hatch", "Point"] {
        assert!(seen.contains_key(k), "{k} örneği yok: {seen:?}");
    }
}

#[test]
fn undo_layers_and_faults() {
    let mut e = new();
    ok(&mut e, json!({"cmd": "layer", "name": "YENİ", "color": 0xFF0000}));
    let id =
        ok(&mut e, json!({"cmd": "add", "layer": "YENİ", "shapes": [{"kind": "point", "p": [1, 2, 3], "name": "P1", "code": "AĞAÇ"}]}))[0];
    let r = e.revision();
    ok(&mut e, json!({"cmd": "layer", "name": "yenİ", "color": 0x00FF00}));
    assert_eq!(e.doc().layers.last().unwrap().color, 0xFF00_FF00u32 as i32);
    let s = call(&mut e, json!({"cmd": "undo"})).unwrap();
    assert_eq!((s["revision"].as_u64(), s["stale"].as_bool()), (Some(r), Some(true)));
    assert_eq!(e.doc().layers.last().unwrap().color, 0xFFFF_0000u32 as i32);
    let i = call(&mut e, json!({"cmd": "info", "ids": [id]})).unwrap();
    assert_eq!((i["single"]["name"].as_str(), i["single"]["code"].as_str(), i["layer"].as_str()), (Some("P1"), Some("AĞAÇ"), Some("YENİ")));
    for bad in [
        json!({"cmd": "delete", "ids": []}),
        json!({"cmd": "delete", "ids": [999]}),
        json!({"cmd": "scale", "ids": [id], "c": [0, 0], "k": 0, "copy": false}),
        json!({"cmd": "mirror", "ids": [id], "a": [0, 0], "b": [0, 0], "copy": false}),
        json!({"cmd": "add", "shapes": [{"kind": "circle", "c": [0, 0], "r": -1}]}),
        json!({"cmd": "add", "shapes": [{"kind": "path", "points": [[0, 0, 0, 0]]}]}),
        json!({"cmd": "add", "shapes": [{"kind": "arc", "a": [0, 0], "b": [1, 1], "c": [2, 2]}]}),
        json!({"cmd": "layer", "name": "a/b", "color": 0}),
        json!({"cmd": "explode", "ids": [id]}),
        json!({"cmd": "vertex", "id": id, "index": 3, "to": [0, 0, 0]}),
    ] {
        let r = e.revision();
        assert!(call(&mut e, bad.clone()).is_err(), "{bad}");
        assert_eq!(e.revision(), r);
    }
}

#[test]
fn vertices_labels_and_properties() {
    let mut e = new();
    let p = add(&mut e, json!({"kind": "path", "closed": true, "points": [[0,0,0,0],[4,0,0,0],[4,3,0,0]]}));
    let l = ok(&mut e, json!({"cmd": "label", "ids": [p], "area": false, "height": 0.2, "digits": 2, "layer": "YAZI"}));
    let s: Vec<String> = l.iter().map(|i| e.entity(*i).unwrap().s[0].clone().unwrap()).collect();
    assert_eq!(s, ["4.00", "3.00", "5.00"]);
    // hepsi üçgenin dışında: alt kenarınki altta, üst kenarı çizgiye yakın
    close(&e.entity(l[0]).unwrap().f[7..9], &[2.0, -0.08]);
    assert_eq!(e.entity(l[0]).unwrap().i[1], 3);
    let a = ok(&mut e, json!({"cmd": "label", "ids": [p], "area": true, "height": 0.2, "digits": 1, "layer": null}))[0];
    assert_eq!(e.entity(a).unwrap().s[0].as_deref(), Some("6.0 m²"));
    close(&e.entity(a).unwrap().f[7..9], &[8.0 / 3.0, 1.0]);
    let p = ok(&mut e, json!({"cmd": "insertVertex", "id": p, "x": 2, "y": -0.1}))[0];
    let p = ok(&mut e, json!({"cmd": "vertex", "id": p, "index": 1, "to": [2, -1, 0]}))[0];
    close(&e.entity(p).unwrap().f, &[0.0, 0.0, 0.0, 0.0, 2.0, -1.0, 0.0, 4.0, 0.0, 0.0, 4.0, 3.0, 0.0]);
    // tek köşesine kot verilen düz çoklu çizgi üç boyutlu olur
    let p = ok(&mut e, json!({"cmd": "vertex", "id": p, "index": 1, "to": [2, -1, 50]}))[0];
    let x = e.entity(p).unwrap();
    assert_eq!((x.kind, x.f[6], x.i[0]), (Kind::Polyline, 50.0, 9));
    let p = ok(&mut e, json!({"cmd": "vertex", "id": p, "index": 1, "to": null}))[0];
    assert_eq!(e.entity(p).unwrap().i.len(), 6);
    let p = ok(&mut e, json!({"cmd": "props", "ids": [p], "layer": "SINIR", "color": 1, "z": 12}))[0];
    let x = e.entity(p).unwrap();
    assert_eq!((x.layer.as_deref(), x.color, x.f[2], x.f[6]), (Some("SINIR"), 1, 12.0, 12.0));
}

/// Kapalı çizginin adı, içindeki yazılardan ortasına en yakın olanıdır; nokta sayıları katman katman.
#[test]
fn names_of_areas_and_point_counts() {
    let (mut e, _) = Editor::new(pegax_edit::blank());
    let mut add = |layer: &str, shape: Value| {
        let r = call(&mut e, json!({"cmd": "add", "shapes": [shape], "layer": layer, "color": null})).unwrap();
        r["added"][0].as_u64().unwrap()
    };
    let path = |p: Value, closed: bool| json!({"kind": "path", "points": p, "closed": closed});
    let square = add("PARSEL", path(json!([[0, 0, 0, 0], [40, 0, 0, 0], [40, 30, 0, 0], [0, 30, 0, 0]]), true));
    // yarım daireye bağlı alan: yazı yalnız yayın içinde
    let round = add("PARSEL", path(json!([[100, 0, 0, 0], [120, 0, 0, 1.0]]), true));
    let open = add("YOL", path(json!([[0, 0, 0, 0], [40, 0, 0, 0], [40, 30, 0, 0]]), false));
    for (x, y, t) in [(3.0, 3.0, "kose"), (19.0, 14.0, "128/4"), (60.0, 10.0, "disarida"), (110.0, 5.0, "daire")] {
        add("YAZI", json!({"kind": "text", "p": [x, y, 0], "height": 2, "text": t}));
    }
    // ortaya daha yakın ama nokta katmanında: noktanın adıdır
    add("A", json!({"kind": "text", "p": [20, 15, 0], "height": 2, "text": "P1 100.25"}));
    for k in 0..3 {
        add(if k == 0 { "A" } else { "B" }, json!({"kind": "point", "p": [k, 1, 5]}));
    }
    let mut title = |id: u64| call(&mut e, json!({"cmd": "info", "ids": [id]})).unwrap()["single"]["title"].clone();
    let round = [title(round), title(open), title(square)];
    assert_eq!(round, [json!("daire"), Value::Null, json!("128/4")]);
    assert_eq!(call(&mut e, json!({"cmd": "info", "ids": [square]})).unwrap()["single"]["title_at"], json!([19.0, 14.0]));
    assert_eq!(call(&mut e, json!({"cmd": "points"})).unwrap(), json!([["B", 2], ["A", 1]]));
}

/// Öne, arkaya, bir nesnenin üstüne: düzey değişir, tek adımda geri alınır; kaydedilecek belge o sıradadır.
#[test]
fn draw_order() {
    let mut e = new();
    let v: Vec<u32> = (0..3).map(|i| line(&mut e, [i as f64, 0.0], [i as f64, 1.0])).collect();
    let xs = |e: &Editor| -> Vec<f64> { e.ordered().unwrap().entities.iter().map(|x| x.f()[0]).collect() };
    assert!(e.ordered().is_none());
    let a = ok(&mut e, json!({"cmd": "arrange", "ids": [v[0]], "front": true}))[0];
    assert_eq!(xs(&e), [1.0, 2.0, 0.0]);
    ok(&mut e, json!({"cmd": "arrange", "ids": [v[2]], "front": false}));
    assert_eq!(xs(&e), [2.0, 1.0, 0.0]);
    // 1, 0'ın üstüne
    ok(&mut e, json!({"cmd": "arrange", "ids": [v[1]], "front": true, "of": a}));
    assert_eq!(xs(&e), [2.0, 0.0, 1.0]);
    assert!(e.undo());
    assert_eq!(xs(&e), [2.0, 1.0, 0.0]);
    // düzey projeye yazılır
    let c: pegax_edit::Changes = serde_json::from_str(&serde_json::to_string(&e.changes()).unwrap()).unwrap();
    let mut f = new();
    f.restore(&c, true);
    assert_eq!(xs(&f), [2.0, 1.0, 0.0]);
    // ekran verisinde her düzey ayrı kovadadır
    let mut levels: Vec<i32> = pegax_model::tessellate(e.doc(), SCREEN).buckets.iter().map(|b| b.level).collect();
    levels.sort_unstable();
    assert_eq!(levels, [-1, 0, 1]);
}

/// Yalıtılan nesneden başkası seçilmez; belge ve sürüm değişmez, geri alınca ekran baştaki halindedir.
#[test]
fn veil_is_temporary() {
    let mut e = new();
    let v: Vec<u32> = (0..3).map(|i| line(&mut e, [i as f64, 0.0], [i as f64, 1.0])).collect();
    let (d, r) = (e.redraw(), e.revision());
    let all = |e: &mut Editor| call(e, json!({"cmd": "all", "visible": []})).unwrap();
    let screen = |e: &Editor| pieces(&[(&d, Some(e.hidden())), (&e.additions(), None)]).0[0];
    call(&mut e, json!({"cmd": "veil", "ids": [v[1]], "only": true})).unwrap();
    assert_eq!((all(&mut e), screen(&e)), (json!([v[1]]), 1));
    assert_eq!((e.revision(), alive(&e).len(), e.is_veiled()), (r, 3, true));
    call(&mut e, json!({"cmd": "unveil"})).unwrap();
    assert_eq!((all(&mut e), screen(&e), e.is_veiled()), (json!(v), 3, false));
    call(&mut e, json!({"cmd": "veil", "ids": [v[1]], "only": false})).unwrap();
    assert_eq!((all(&mut e), screen(&e)), (json!([v[0], v[2]]), 2));
}

/// Arama: adı yazılanla başlayan önce; yazının içinde durduğu en küçük kapalı çizgi parseldir.
#[test]
fn find_by_name() {
    let mut e = new();
    let square = |r: f64| json!({"kind": "path", "closed": true, "points": [[-r, -r, 0, 0], [r, -r, 0, 0], [r, r, 0, 0], [-r, r, 0, 0]]});
    let block = add(&mut e, square(50.0));
    let parcel = add(&mut e, square(10.0));
    let text = add(&mut e, json!({"kind": "text", "p": [1, 1, 0], "height": 1, "rot": 0, "text": "128/47"}));
    let point = add(&mut e, json!({"kind": "point", "p": [30, 0, 5], "name": "P47", "code": ""}));
    let exact = add(&mut e, json!({"kind": "point", "p": [31, 0, 5], "name": "47", "code": ""}));
    let ids = |v: Value| v.as_array().unwrap().iter().map(|r| r["id"].as_u64().unwrap() as u32).collect::<Vec<_>>();
    let mut find = |q: &str, limit: usize| ids(call(&mut e, json!({"cmd": "find", "text": q, "limit": limit})).unwrap());
    assert_eq!(find("47", 9), [exact, point, text]);
    assert_eq!((find("p47", 9), find("128", 9), find("47", 1), find(" ", 9)), (vec![point], vec![text], vec![exact], vec![]));
    let mut around = |x: f64, y: f64| call(&mut e, json!({"cmd": "around", "x": x, "y": y})).unwrap();
    assert_eq!((around(1.0, 1.0), around(20.0, 0.0), around(60.0, 0.0)), (json!(parcel), json!(block), Value::Null));
}

/// 45° dönük birim pencere: kutusu (−√½…√½, 0…√2) ama köşesindeki nokta pencerenin dışındadır.
#[test]
fn turned_window() {
    let mut e = new();
    let inner = line(&mut e, [0.0, 0.2], [0.0, 1.2]);
    let corner = line(&mut e, [0.6, 0.0], [0.7, 0.1]);
    let cross = line(&mut e, [0.0, 0.7], [5.0, 0.7]);
    let arc = add(&mut e, json!({"kind": "circle", "c": [0, 0.7], "r": 0.4}));
    let w = |crossing| json!({"cmd": "window", "a": [0, 0], "b": [0, 2f64.sqrt()], "turn": PI / 4.0, "crossing": crossing, "visible": []});
    assert_eq!(call(&mut e, w(false)).unwrap(), json!([inner, arc]));
    assert_eq!(call(&mut e, w(true)).unwrap(), json!([inner, cross, arc]));
    let b = call(&mut e, json!({"cmd": "extent", "ids": [corner, inner]})).unwrap();
    assert_eq!(b, json!([0.0, 0.0, 0.7, 1.2]));
}

/// 10 km uzaktaki 0,1 mm aralıklı iki uzun çizgi yakın bakış parçasında 1e-7 m içinde yerindedir; uzaktaki parça gelmez.
#[test]
fn detail_is_exact() {
    let mut e = new();
    let (x, y) = (487_250.0, 4_182_000.0);
    line(&mut e, [x, y], [x + 1.0, y]);
    let d = 1e-4;
    line(&mut e, [x - 20_000.0, y + 9_000.0], [x + 20_000.0, y + 9_000.0]);
    line(&mut e, [x - 20_000.0, y + 9_000.0 + d], [x + 20_000.0, y + 9_000.0 + d]);
    let q = [x + 8_999.9, y + 8_999.9, x + 9_000.1, y + 9_000.1];
    let v = e.detail(q, 100).unwrap();
    let mut s: Vec<[f32; 4]> = v.buckets.iter().flat_map(|b| b.segs.clone()).collect();
    s.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert_eq!((s.len(), v.origin), (2, [x + 9_000.0, y + 9_000.0]));
    assert!((s[0][1] as f64).abs() < 1e-7 && (s[1][1] as f64 - d).abs() < 1e-7 && (s[1][3] as f64 - d).abs() < 1e-7, "{s:?}");
    assert!((s[0][0] as f64 + 0.1).abs() < 1e-6 && (s[0][2] as f64 - 0.1).abs() < 1e-6, "{s:?}");
    assert!(e.detail(q, 1).is_none());
}

/// Tek seferlik yakalama: istenen tür, nesnenin uzak bir yerine gelince de bulunur.
#[test]
fn a_named_snap_reaches_across_the_object() {
    let mut e = new();
    add(&mut e, json!({"kind": "circle", "c": [30, 0], "r": 5, "z": 7}));
    add(&mut e, json!({"kind": "path", "points": [[100, 0, 0, 0], [140, 0, 0, 0]]}));
    let mut at = |x: f64, y: f64, only: Value| {
        let s = call(&mut e, json!({"cmd": "snap", "x": x, "y": y, "max": 0.5, "from": null, "visible": [], "only": only})).unwrap();
        (s["x"].as_f64(), s["y"].as_f64())
    };
    assert_eq!(at(33.0, 4.0, json!("center")), (Some(30.0), Some(0.0)));
    assert_eq!(at(110.0, 0.1, json!("mid")), (Some(120.0), Some(0.0)));
    assert_eq!(at(125.0, 0.0, json!("end")), (Some(140.0), Some(0.0)));
    // istenmeden merkez ancak yanına gelince önerilir; tür nesnede yoksa nokta yoktur
    assert_ne!(at(33.0, 4.0, Value::Null), (Some(30.0), Some(0.0)));
    assert_eq!(at(110.0, 0.0, json!("center")), (None, None));
}
