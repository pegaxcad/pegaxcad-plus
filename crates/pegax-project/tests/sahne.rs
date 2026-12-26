//! Üç boyutlu görünümün verisi, kapalı formüllerle: düzlem arazi (z = 100 − 0,02x − 0,005y, `testdata/altyapi/sebeke.dxf`).

use pegax_project::{SceneQuery, UtilitySettings, Work};
use serde_json::{json, Value};
use std::path::Path;

const X: f64 = 466_000.0;
const Y: f64 = 4_205_000.0;

struct Mesh {
    part: u32,
    color: u32,
    values: Vec<f64>,
    points: Vec<[f64; 3]>,
    index: Vec<usize>,
}
struct Scene {
    road: [f64; 2],
    buildings: [u32; 2],
    meshes: Vec<Mesh>,
}
/// `Scene::encode`'un tersi; noktalar örneğin yerel koordinatında (X, Y düşülmüş).
fn decode(b: &[u8]) -> Scene {
    let f = |i: usize| f64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let origin = [f(0) - X, f(8) - Y, f(16)];
    let mut at = 56;
    let meshes = (0..u(40))
        .map(|_| {
            let (part, color, n, k, w) = (u(at), u(at + 4), u(at + 8) as usize, u(at + 12) as usize, u(at + 16) as usize);
            at += 20;
            let v = |i: usize| f32::from_le_bytes(b[at + 4 * i..at + 4 * i + 4].try_into().unwrap()) as f64;
            let points = (0..n).map(|i| [0, 1, 2].map(|j| v(3 * i + j) + origin[j])).collect();
            let index = (0..k).map(|i| u(at + 12 * n + 4 * i) as usize).collect();
            let values = (0..w).map(|i| v(3 * n + k + i)).collect();
            at += 12 * n + 4 * (k + w);
            Mesh { part, color, points, index, values }
        })
        .collect();
    assert_eq!(at, b.len());
    Scene { road: [f(24), f(32)], buildings: [u(48), u(52)], meshes }
}
fn part(s: &Scene, k: u32) -> &Mesh {
    s.meshes.iter().find(|m| m.part == k).unwrap_or_else(|| panic!("parça yok: {k}"))
}
fn plan(m: &Mesh) -> f64 {
    let p = |i: usize| m.points[m.index[i]];
    let area = |k: usize| {
        let (a, b, c) = (p(3 * k), p(3 * k + 1), p(3 * k + 2));
        ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
    };
    (0..m.index.len() / 3).map(area).sum()
}
fn ground(x: f64, y: f64) -> f64 {
    100.0 - 0.02 * x - 0.005 * y
}
fn open(more: Value) -> Work {
    open_file("altyapi/sebeke.dxf", more)
}
fn open_file(file: &str, more: Value) -> Work {
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata").join(file)).unwrap().0;
    let mut s = json!({ "ground": { "kind": "points", "layer": null } });
    s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let r = w.terrain().update(&serde_json::from_value(s).unwrap());
    assert!(r.surface.is_some());
    w
}

#[test]
fn nothing_without_a_surface() {
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/altyapi/sebeke.dxf")).unwrap().0;
    assert!(w.scene(&SceneQuery::default()).is_empty());
}

#[test]
fn ground_and_level() {
    let s = decode(&open(json!({ "reference": { "kind": "level", "z": 99.0 } })).scene(&SceneQuery::default()));
    let g = part(&s, 0);
    assert!((plan(g) - 300.0 * 180.0).abs() < 1e-3);
    assert!(g.points.iter().all(|p| (p[2] - ground(p[0], p[1])).abs() < 1e-4));
    assert!((plan(part(&s, 1)) - 300.0 * 180.0).abs() < 1e-3);
    assert_eq!((s.road[1], s.meshes.len()), (0.0, 2));
    // sınırı olan kot yalnız sınırın içidir; L biçimli
    let l: Vec<[f64; 2]> =
        [[0.0, 0.0], [60.0, 0.0], [60.0, 20.0], [20.0, 20.0], [20.0, 50.0], [0.0, 50.0]].map(|p| [p[0] + X, p[1] + Y]).into();
    let s = decode(&open(json!({ "reference": { "kind": "level", "z": 99.0 }, "boundary": l })).scene(&SceneQuery::default()));
    assert!((plan(part(&s, 1)) - 1800.0).abs() < 1e-3);
}

/// Doğuya giden düz yol, zeminden `up` m yukarıda (eksi: kazı); kırmızı çizgi zeminle aynı eğimdedir.
fn road(up: f64) -> Work {
    let (a, b) = ([0.0, 50.0], [200.0, 50.0]);
    let pvi = |s: f64, p: [f64; 2]| json!({ "s": 1000.0 + s, "z": ground(p[0], p[1]) + up, "l": 0 });
    open(json!({ "road": {
        "pis": [{ "x": a[0] + X, "y": a[1] + Y }, { "x": b[0] + X, "y": b[1] + Y }],
        "pvis": [pvi(0.0, a), pvi(200.0, b)], "class": "4", "topo": "flat", "start": 1000
    } }))
}

#[test]
fn the_road_replaces_the_ground_under_it() {
    for up in [3.0, -3.0] {
        let w = road(up);
        let s = decode(&w.scene(&SceneQuery::default()));
        assert_eq!(s.road, [1000.0, 200.0]);
        let g = part(&s, 0);
        // zemin düzlemdedir; ayak izinin her yerinde kesilmiştir
        assert!(g.points.iter().all(|p| (p[2] - ground(p[0], p[1])).abs() < 1e-4));
        let slopes = part(&s, if up > 0.0 { 4 } else { 3 });
        let top = part(&s, 2);
        let whole = plan(g) + plan(top) + plan(slopes);
        assert!((whole - 300.0 * 180.0).abs() < 0.05, "{up}: {whole}");
        // şevin dış ucu zemindedir, platform kenarı kırmızı çizgiyle deverin verdiği yerdedir
        let ends: Vec<&[f64; 3]> = slopes.points.iter().filter(|p| (p[2] - ground(p[0], p[1])).abs() < 1e-3).collect();
        assert!(ends.len() > 80);
        let axis: Vec<f64> = top.points.iter().filter(|p| (p[1] - 50.0).abs() < 1e-6).map(|p| p[2] - ground(p[0], 50.0) - up).collect();
        assert!(!axis.is_empty() && axis.iter().all(|d| d.abs() < 1e-3));
        // yolun üstünde zemin üçgeni kalmaz
        let on = |k: usize| {
            let p = [0, 1, 2].map(|i| g.points[g.index[3 * k + i]]);
            let c = [0, 1].map(|i| (p[0][i] + p[1][i] + p[2][i]) / 3.0);
            c[0] > 0.0 && c[0] < 200.0 && (c[1] - 50.0).abs() < 3.0
        };
        assert!(!(0..g.index.len() / 3).any(on));
        // sürüş: eşit aralıklı, sağ (güney) şeritte
        let d = part(&s, 5);
        assert_eq!(d.points.len(), 201);
        assert!(d.points.iter().enumerate().all(|(i, p)| (p[0] - i as f64).abs() < 1e-3 && p[1] < 49.0 && p[1] > 46.0));
    }
}

#[test]
fn drawing_lies_on_the_ground() {
    let w = road(0.5);
    let layers = w.drawing().layers.len();
    let of = |visible: Vec<bool>| decode(&w.scene(&SceneQuery { visible: Some(visible), ..Default::default() }));
    assert!(of(vec![false; layers]).meshes.iter().all(|m| m.part != 10));
    let length = |layer: &str| {
        let s = of(w.drawing().layers.iter().map(|l| l.name == layer).collect());
        let m = part(&s, 10);
        assert!(m.points.iter().all(|p| (p[2] - ground(p[0], p[1])).abs() < 1e-3));
        m.index.chunks(2).map(|i| (m.points[i[0]][0] - m.points[i[1]][0]).hypot(m.points[i[0]][1] - m.points[i[1]][1])).sum::<f64>()
    };
    // yola değmeyen çizgiler bütündür; yolu kesenin platform ve şevlerin üstündeki parçası yoktur
    assert!((length("YAGMUR") - 260.0).abs() < 1e-3);
    let whole = 200.0 + 60.0 + 60.0 + 50.0 + 20.0 * std::f64::consts::PI;
    let sum = length("KANAL");
    assert!(sum < whole - 10.0 && sum > whole - 40.0, "{sum}");
}

#[test]
fn pipes_and_manholes() {
    let w = open(json!({}));
    let u = json!({ "sewer": { "layer": "KANAL", "population": 2000, "perHead": 100 },
        "water": { "layer": "SU", "population": 1000, "nodes": [{ "at": [X - 50.0, Y], "head": 150 }] } });
    let settings: UtilitySettings = serde_json::from_value(u.clone()).unwrap();
    let s = decode(&w.scene(&SceneQuery { utility: Some(settings.clone()), ..Default::default() }));
    let task = serde_json::from_value(json!({ "module": "utility", "job": { "do": "solve", "net": "sewer", "settings": u } })).unwrap();
    let r = w.run(task).unwrap();
    // borunun en alçak noktası akar kotudur (küçük eğimin kosinüsü kadar farkla)
    let low = |m: &Mesh| m.points.iter().map(|p| p[2]).fold(f64::INFINITY, f64::min);
    let invert = r["pipes"].as_array().unwrap().iter().map(|p| p["down"].as_f64().unwrap()).fold(f64::INFINITY, f64::min);
    assert!((low(part(&s, 6)) - invert).abs() < 1e-3);
    let shafts = part(&s, 9);
    assert_eq!(shafts.points.len(), 9 * 32);
    let top = shafts.points.chunks(32).all(|m| {
        let c = [0, 1].map(|i| m[16..].iter().map(|p| p[i]).sum::<f64>() / 16.0);
        m[16..].iter().all(|p| (p[2] - ground(c[0], c[1])).abs() < 1e-3)
    });
    assert!(top);
    // içme suyu borusunun üstü örtü kadar derinde
    let cover = settings.water.cover;
    let near = part(&s, 8)
        .points
        .iter()
        .filter(|p| (p[0] + 50.0).abs() < 1e-3 || (p[0] + 50.0).abs() < 0.01)
        .map(|p| p[2])
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((near - (ground(-50.0, 0.0) - cover)).abs() < 0.05, "{near}");
}

/// `testdata/uc_boyut/nesneler.dxf` (`referans/sentetik_3b.py`): zemin 100 + 0,05x + 0,02y, tasarım 105 + 0,02y.
fn models(more: Value) -> Work {
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/uc_boyut/nesneler.dxf")).unwrap().0;
    let layer = |name: &str| w.drawing().layers.iter().position(|l| l.name == name).unwrap();
    let mut s = json!({ "ground": { "kind": "points", "layer": layer("ZEMIN") } });
    if more == "design" {
        s["reference"] = json!({ "kind": "surface", "source": { "kind": "points", "layer": layer("TASARIM") } });
    }
    assert!(w.terrain().update(&serde_json::from_value(s).unwrap()).surface.is_some());
    w
}
fn rise(x: f64, y: f64) -> f64 {
    100.0 + 0.05 * x + 0.02 * y
}

#[test]
fn difference_is_exact() {
    let w = models(json!("design"));
    let s = decode(&w.scene(&SceneQuery { difference: true, ..Default::default() }));
    let m = part(&s, 12);
    assert_eq!(m.values.len(), m.points.len());
    // parçalar iki üçgenlemenin ortak bölümüdür: her köşe zemindedir, değeri iki düzlemin farkıdır
    assert!(m.points.iter().all(|p| (p[2] - rise(p[0], p[1])).abs() < 1e-4));
    assert!(m.points.iter().zip(&m.values).all(|(p, v)| (v - (0.05 * p[0] - 5.0)).abs() < 1e-4));
    assert!((plan(m) - 200.0 * 160.0).abs() < 1e-2, "{}", plan(m));
    // sıfır çizgisinden kesilen parçaların hacmi kapalı formülle aynı: ∫ 0,05u du · 160 = 40 000 m³
    let mut volume = [0.0; 2];
    for t in m.index.as_chunks::<3>().0.iter() {
        let p = [0, 1, 2].map(|k| m.points[t[k]]);
        let v: f64 = t.iter().map(|k| m.values[*k]).sum::<f64>() / 3.0;
        let a = ((p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1])).abs() / 2.0;
        volume[(v < 0.0) as usize] += (v * a).abs();
    }
    assert!((volume[0] - volume[1]).abs() < 1.0 && (volume[0] - 40_000.0).abs() < 0.05 * 40_000.0, "{volume:?}");
    assert!((volume[0] - volume[1]).abs() < 1.0);
    // sabit kotla, sınırın içinde
    let w = open(
        json!({ "reference": { "kind": "level", "z": 99.0 }, "boundary": [[X, Y], [X + 60.0, Y], [X + 60.0, Y + 20.0], [X, Y + 20.0]] }),
    );
    let s = decode(&w.scene(&SceneQuery { difference: true, ..Default::default() }));
    let m = part(&s, 12);
    assert!((plan(m) - 1200.0).abs() < 1e-2);
    assert!(m.points.iter().zip(&m.values).all(|(p, v)| (v - (ground(p[0], p[1]) - 99.0)).abs() < 1e-4));
    // istenmeyince gönderilmez
    assert!(decode(&w.scene(&SceneQuery::default())).meshes.iter().all(|m| m.part != 12));
}

/// Fark istenince zemin yolun altında kesilmez.
#[test]
fn difference_leaves_the_road_out() {
    let w = road(3.0);
    let s = decode(&w.scene(&SceneQuery { difference: true, ..Default::default() }));
    assert!((plan(part(&s, 0)) - 300.0 * 180.0).abs() < 1e-3);
    assert_eq!((s.road[1], s.meshes.len()), (0.0, 1));
}

#[test]
fn objects_stand_at_their_own_height() {
    let w = models(json!(null));
    let visible: Vec<bool> = w.drawing().layers.iter().map(|_| true).collect();
    let s = decode(&w.scene(&SceneQuery { visible: Some(visible.clone()), objects: true, ..Default::default() }));
    // üç kare yüz (ikişer), bir üçgen, blok içindeki yüz
    let faces: Vec<&Mesh> = s.meshes.iter().filter(|m| m.part == 13).collect();
    assert_eq!(faces.iter().map(|m| m.index.len() / 3).sum::<usize>(), 9);
    let all: Vec<[f64; 3]> = faces.iter().flat_map(|m| m.points.clone()).collect();
    let has = |p: [f64; 3]| all.iter().any(|q| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-3));
    // blok 3 × 6 büyütülüp 90° dönmüş: (1, 0, 1) köşesi 3 m kuzeyde, 6 m yukarıdadır
    for p in [[160.0, 130.0, 120.0], [175.0, 120.0, 120.0], [20.0, 133.0, 121.0], [20.0, 130.0, 115.0]] {
        assert!(has(p), "{p:?}");
    }
    let edges: Vec<[f64; 3]> = s.meshes.iter().filter(|m| m.part == 14).flat_map(|m| m.points.clone()).collect();
    let near = |p: [f64; 3]| edges.iter().any(|q| (0..3).all(|k| (p[k] - q[k]).abs() < 1e-3));
    // 3B çoklu çizgi, kotlu çizgi, yarım daire (alt noktası)
    for p in [[10.0, 80.0, 125.0], [100.0, 80.0, 120.0], [10.0, 90.0, 110.0], [40.0, 80.0, 118.0]] {
        assert!(near(p), "{p:?}");
    }
    // kotlu nesne ayrıca araziye serilmez, kotsuz çizgi serilir
    let draped: Vec<&Mesh> = s.meshes.iter().filter(|m| m.part == 10).collect();
    let on = |y: f64| draped.iter().flat_map(|m| &m.points).filter(|p| (p[1] - y).abs() < 1e-6).count();
    assert!(on(100.0) > 2 && on(80.0) == 0);
    assert!(draped.iter().flat_map(|m| &m.points).all(|p| (p[2] - rise(p[0], p[1])).abs() < 1e-3));
    // katmanı görünmeyen nesne yoktur
    let hidden: Vec<bool> = w.drawing().layers.iter().map(|l| l.name != "NESNE").collect();
    let s = decode(&w.scene(&SceneQuery { visible: Some(hidden), objects: true, ..Default::default() }));
    assert!(s.meshes.iter().all(|m| m.part != 13));
    // istenmeyince hepsi serilir
    let s = decode(&w.scene(&SceneQuery { visible: Some(visible), ..Default::default() }));
    assert!(s.meshes.iter().all(|m| m.part < 13));
}

#[test]
fn buildings_rise_from_the_ground() {
    let w = models(json!(null));
    let buildings = serde_json::from_value(json!({ "layer": "bina", "height": 6, "floor": 3 })).unwrap();
    let s = decode(&w.scene(&SceneQuery { buildings: Some(buildings), ..Default::default() }));
    // dördü yükselir (avlunun kendisi ayrı yapıdır), zeminin dışındaki yükselmez
    assert_eq!(s.buildings, [4, 1]);
    let m = part(&s, 15);
    assert_eq!(m.color, 0);
    let top = |x: f64, y: f64| {
        m.points.iter().filter(|p| (p[0] - x).abs() < 1e-3 && (p[1] - y).abs() < 1e-3).map(|p| p[2]).fold(f64::MIN, f64::max)
    };
    // kat yazısı 3 × 3 m; yazılı yükseklik; varsayılan. Yükseklik en yüksek köşedeki zeminden
    assert!((top(20.0, 20.0) - (rise(40.0, 30.0) + 9.0)).abs() < 1e-3);
    assert!((top(60.0, 20.0) - (rise(70.0, 30.0) + 12.5)).abs() < 1e-3);
    assert!((top(100.0, 20.0) - (rise(130.0, 40.0) + 6.0)).abs() < 1e-3);
    // çatıların plan alanı: 200 + 100 + (600 − 100) + 100
    assert!((plan(m) - 900.0).abs() < 1e-2, "{}", plan(m));
}
