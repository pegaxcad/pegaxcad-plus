//! Yalnız seçilen nesnelerden kurulan yüzey (`UCGEN`): kaynağı katman değil nesnelerin kendisidir.

use pegax_model::{Entity, Kind};
use pegax_project::{State, Task, Work};
use pegax_terrain::{Settings, Source};
use pegax_tin::prism::{volume, Design};
use pegax_tin::Tin;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;

fn file(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/yuzey").join(name)
}
fn take(w: &Work, job: Value) -> Value {
    let task: Task = serde_json::from_value(json!({"module": "surface", "job": job})).unwrap();
    w.run(task).unwrap_or_else(|e| panic!("{e:?}"))
}
fn group(w: &Work, name: &str, ids: &[u32]) {
    w.editor().set_group(name, ids).unwrap();
}
fn point(p: [f64; 3], layer: &str) -> Entity {
    Entity { s: vec![None, None], layer: Some(layer.into()), ..Entity::new(Kind::Point, p.to_vec(), vec![]) }
}
fn settings(input: Value, edge: f64) -> Settings {
    serde_json::from_value(json!({
        "ground": { "kind": "named", "id": 1 },
        "surfaces": [{ "id": 1, "name": "Yüzey 1", "breaklines": true, "maxEdge": edge, "inputs": [input] }],
    }))
    .unwrap()
}
fn surface(w: &Work, s: &Settings) -> Arc<Tin> {
    let r = w.update_terrain(s);
    assert!(r.surfaces[0].info.is_some());
    w.current_terrain().surface(Some(1)).unwrap()
}
/// Üçgenler, köşelerinin yeriyle.
fn triangles(t: &Tin) -> Vec<[[i64; 3]; 3]> {
    let mm = |i: usize| [t.m.x[i] + t.m.origin[0], t.m.y[i] + t.m.origin[1], t.m.z[i]].map(|v| (v * 1000.0).round() as i64);
    let mut out: Vec<_> = (0..t.m.triangle_count())
        .map(|k| {
            let mut c = t.m.corners(k).map(mm);
            c.sort_unstable();
            c
        })
        .collect();
    out.sort_unstable();
    out
}
/// Tasarımdaki iki pencere, üç nokta çıkınca: `referans/sentetik_vadi.py`.
fn chosen(w: &Work) -> Vec<u32> {
    let e = w.editor();
    let t = &e.doc().entities;
    let within = |f: &[f64], w: [f64; 4]| {
        let (x, y) = (f[0] - 421000.0, f[1] - 4182000.0);
        w[0] <= x && x <= w[2] && w[1] <= y && y <= w[3]
    };
    let mut out: Vec<u32> = (0..t.len() as u32)
        .filter(|i| {
            let r = t.get(*i as usize);
            r.kind() == Kind::Point && (within(r.f(), [236.0, 96.0, 284.0, 166.0]) || within(r.f(), [288.0, 62.0, 378.0, 166.0]))
        })
        .collect();
    assert_eq!(out.len(), 97);
    out.sort_by(|a, b| t.get(*a as usize).f()[0].total_cmp(&t.get(*b as usize).f()[0]));
    out.truncate(94);
    out
}

#[test]
fn only_the_chosen_points() {
    let w = Work::open(file("vadi.dxf")).unwrap().0;
    let ids = chosen(&w);
    let seen = take(&w, json!({ "do": "take", "ids": ids, "draw": 10000 }));
    assert_eq!([&seen["points"], &seen["zeros"], &seen["flat"], &seen["lonely"]], [&json!(94), &json!(0), &json!(0), &json!(0)]);
    // iki pencerenin arasında kalan tek nokta yüzeyin içindedir; seçilenlerden biri bırakılınca iki tane olur
    let between = seen["left"].as_array().unwrap().clone();
    assert_eq!(between.len(), 1);
    {
        let e = w.editor();
        let f = e.doc().entities.get(between[0].as_u64().unwrap() as usize).f().to_vec();
        assert!((f[0] - 421278.56).abs() < 0.006 && (f[1] - 4182086.42).abs() < 0.006);
    }
    let inner = {
        let e = w.editor();
        let t = &e.doc().entities;
        // ortadaki nokta
        *ids.iter()
            .min_by(|a, b| {
                let far = |i: u32| (t.get(i as usize).f()[0] - 421330.0).hypot(t.get(i as usize).f()[1] - 4182110.0);
                far(**a).total_cmp(&far(**b))
            })
            .unwrap()
    };
    let rest: Vec<u32> = ids.iter().copied().filter(|i| *i != inner).collect();
    let left = take(&w, json!({ "do": "take", "ids": rest }))["left"].clone();
    assert!(left.as_array().unwrap().len() == 2 && left.as_array().unwrap().contains(&json!(inner)));

    group(&w, "*yuzey-1", &ids);
    let edge = seen["edge"].as_f64().unwrap();
    let s = settings(json!({ "kind": "objects", "group": "*yuzey-1" }), edge);
    let own = surface(&w, &s);
    assert_eq!(own.m.x.len(), 94);
    assert!(own.m.z.iter().all(|z| *z < 130.0), "pafta çizelgesinin noktaları girmez");
    assert_eq!(own.m.triangle_count(), seen["triangles"].as_u64().unwrap() as usize);
    // seçilince kalın çizilen sınırın alanı, üçgenlerin alanlarının toplamıdır
    let rings: Vec<Vec<[f64; 2]>> = serde_json::from_value(take(&w, json!({ "do": "outline", "id": 1 }))).unwrap();
    let cross = |o: [f64; 2], a: [f64; 2], b: [f64; 2]| ((a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])) / 2.0;
    let ring: f64 = rings.iter().map(|r| r.windows(2).map(|w| cross(r[0], w[0], w[1])).sum::<f64>()).sum();
    let whole: f64 = (0..own.m.triangle_count())
        .map(|k| {
            let [a, b, c] = own.m.corners(k).map(|i| [own.m.x[i], own.m.y[i]]);
            cross(a, b, c).abs()
        })
        .sum();
    assert!((ring.abs() - whole).abs() < 1e-5, "{ring} {whole}");

    // yalnız o noktaları taşıyan dosyada katmandan kurulanla aynı
    let other = Work::open(file("vadi_94.dxf")).unwrap().0;
    let alone = surface(&other, &settings(json!({ "kind": "points", "layer": null }), edge));
    assert_eq!(triangles(&own), triangles(&alone));
    let [a, b] = [&own, &alone].map(|t| volume(t, Design::Level(105.0), None));
    assert_eq!([a.cut.to_bits(), a.fill.to_bits()], [b.cut.to_bits(), b.fill.to_bits()]);

    // aynı katmana eklenen nokta girmez; seçili nokta taşınınca ve silinince yenilenir, geri alınca döner
    w.editor().commit(vec![], &[point([421330.0, 4182110.0, 150.0], "ALIM")]).unwrap();
    assert_eq!(triangles(&surface(&w, &s)), triangles(&own));
    w.editor().call(serde_json::from_value(json!({ "cmd": "props", "ids": [ids[0]], "z": 101.25 })).unwrap()).unwrap();
    let moved = surface(&w, &s);
    assert_eq!(moved.m.x.len(), 94);
    assert_ne!(triangles(&moved), triangles(&own));
    w.editor().commit(vec![ids[1]], &[]).unwrap();
    assert_eq!(surface(&w, &s).m.x.len(), 93);
    assert!(w.editor().undo() && w.editor().undo());
    assert_eq!(triangles(&surface(&w, &s)), triangles(&own));

    // dosyaya yazılıp okununca kaynak yine o nesnelerdir
    let at = std::env::temp_dir().join(format!("pegax-secilen-{}.pegax", std::process::id()));
    let visible = vec![true; w.editor().doc().layers.len()];
    let state = State { crs: 5254, visible, terrain_open: false, terrain: Some(s.clone()), modules: Default::default() };
    w.save_project(&at, state).unwrap();
    let o = pegax_project::open(&at).unwrap();
    let back = Work::open(o.drawing.unwrap()).unwrap().0;
    let r = back.restore(&o.project);
    std::fs::remove_file(&at).unwrap();
    let after = r.terrain.unwrap();
    assert_eq!(after.ground, Source::Named { id: 1 });
    assert_eq!(triangles(&surface(&back, &after)), triangles(&own));
    // gizli grup kullanıcının listesinde görünmez ve tıklamayı büyütmez
    let e = back.editor();
    assert!(e.shown_groups().is_empty() && e.groups().len() == 1);
    let one = e.groups()[0].ids[0];
    assert_eq!(e.with_groups(vec![one]), [one]);
}

#[test]
fn zero_levels_lines_and_faces() {
    let w = Work::blank().0;
    let grid = |k: usize| [(k % 5) as f64 * 10.0, (k / 5) as f64 * 10.0];
    let list: Vec<Entity> =
        (0..25).map(|k| point([grid(k)[0], grid(k)[1], if k == 12 || k == 7 { 0.0 } else { 100.0 + k as f64 / 10.0 }], "N")).collect();
    let mut ids = w.editor().commit(vec![], &list).unwrap();
    // ötekiler 100 m'deyken 0,000 şüphelidir; sorulmadan alınmaz
    let seen = take(&w, json!({ "do": "take", "ids": ids }));
    assert_eq!([&seen["points"], &seen["zeros"], &seen["doubtful"], &seen["vertices"]], [&json!(23), &json!(2), &json!(true), &json!(23)]);
    assert_eq!(take(&w, json!({ "do": "take", "ids": ids, "zero": true }))["vertices"], json!(25));
    // kotlar 0'ın çevresindeyse 0 da ölçülmüş bir kottur
    let sea: Vec<Entity> = (0..25).map(|k| point([grid(k)[0] + 500.0, grid(k)[1], (k as f64 - 12.0) / 4.0], "D")).collect();
    let sea = w.editor().commit(vec![], &sea).unwrap();
    let seen = take(&w, json!({ "do": "take", "ids": sea }));
    assert_eq!([&seen["points"], &seen["zeros"], &seen["doubtful"]], [&json!(25), &json!(1), &json!(false)]);
    // kotsuz nokta ve çizgi girmez, uymayan tür sayılır
    let flat = Entity::new(Kind::Line, vec![0.0, 0.0, 0.0, 9.0, 9.0, 0.0], vec![]);
    let hard = Entity::new(Kind::Line, vec![3.0, 0.0, 95.0, 3.0, 40.0, 95.0], vec![]);
    let circle = Entity::new(Kind::Circle, vec![0.0, 0.0, 0.0, 5.0], vec![]);
    ids.extend(w.editor().commit(vec![], &[point([5.0, 5.0, f64::NAN], "N"), flat, hard, circle]).unwrap());
    let seen = take(&w, json!({ "do": "take", "ids": ids }));
    assert_eq!([&seen["points"], &seen["lines"], &seen["flat"], &seen["unfit"]], [&json!(23), &json!(1), &json!(2), &json!(1)]);
    group(&w, "*yuzey-1", &ids);
    let t = surface(&w, &settings(json!({ "kind": "objects", "group": "*yuzey-1" }), 0.0));
    // çizgi kırık hattır: üstünde kot çizginindir
    assert!((t.z_at(3.0, 27.0) - 95.0).abs() < 1e-9, "{}", t.z_at(3.0, 27.0));

    // 3B yüz hazır üçgendir ve noktalardan kurulanın üstündedir
    let face = Entity::new(Kind::Face3d, vec![10.0, 10.0, 50.0, 30.0, 10.0, 50.0, 30.0, 30.0, 50.0, 10.0, 30.0, 50.0], vec![0]);
    let f = w.editor().commit(vec![], &[face]).unwrap();
    let alone = take(&w, json!({ "do": "take", "ids": f }));
    assert_eq!([&alone["faces"], &alone["triangles"]], [&json!(2), &json!(2)]);
    ids.extend(f);
    group(&w, "*yuzey-1", &ids);
    let t = surface(&w, &settings(json!({ "kind": "objects", "group": "*yuzey-1" }), 0.0));
    assert!((t.z_at(20.0, 22.0) - 50.0).abs() < 1e-9);
}

/// Sınır yalnız dıştan siler: iki küme arasındaki uzun üçgenler gider, içteki boşluk kapalı kalır.
#[test]
fn the_edge_limit_trims_only_outside() {
    let w = Work::blank().0;
    // 11 × 11 karenin ortasında 6 × 6'lık boşluk, uzakta tek nokta
    let mut list: Vec<Entity> = (0..121)
        .map(|k| [(k % 11) as f64 * 5.0, (k / 11) as f64 * 5.0])
        .filter(|p| !(10.0..=40.0).contains(&p[0]) || !(10.0..=40.0).contains(&p[1]))
        .map(|p| point([p[0], p[1], 10.0], "N"))
        .collect();
    list.push(point([400.0, 25.0, 10.0], "N"));
    let ids = w.editor().commit(vec![], &list).unwrap();
    let all = take(&w, json!({ "do": "take", "ids": ids, "edge": 0.0 }));
    let cut = take(&w, json!({ "do": "take", "ids": ids }));
    assert_eq!(all["removed"], json!(0));
    assert!(cut["removed"].as_u64().unwrap() > 0 && cut["lonely"] == json!(1), "{cut}");
    group(&w, "*yuzey-1", &ids);
    let t = surface(&w, &settings(json!({ "kind": "objects", "group": "*yuzey-1" }), 12.0));
    // en uzun iç kenar 40 m'dir ama delik açılmaz
    let area: f64 = volume(&t, Design::Level(9.0), None).cut;
    assert!((area - 2500.0).abs() < 1e-6, "{area}");
}
