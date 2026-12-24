//! Üç boyutlu görünümün verisi, kapalı formüllerle: düzlem arazi (z = 100 − 0,02x − 0,005y, `testdata/altyapi/sebeke.dxf`).

use pegax_project::{UtilitySettings, Work};
use serde_json::{json, Value};
use std::path::Path;

const X: f64 = 466_000.0;
const Y: f64 = 4_205_000.0;

struct Mesh {
    part: u32,
    points: Vec<[f64; 3]>,
    index: Vec<usize>,
}
struct Scene {
    road: [f64; 2],
    meshes: Vec<Mesh>,
}
/// `Scene::encode`'un tersi; noktalar örneğin yerel koordinatında (X, Y düşülmüş).
fn decode(b: &[u8]) -> Scene {
    let f = |i: usize| f64::from_le_bytes(b[i..i + 8].try_into().unwrap());
    let u = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let origin = [f(0) - X, f(8) - Y, f(16)];
    let mut at = 48;
    let meshes = (0..u(40))
        .map(|_| {
            let (part, n, k) = (u(at), u(at + 8) as usize, u(at + 12) as usize);
            at += 16;
            let v = |i: usize| f32::from_le_bytes(b[at + 4 * i..at + 4 * i + 4].try_into().unwrap()) as f64;
            let points = (0..n).map(|i| [0, 1, 2].map(|j| v(3 * i + j) + origin[j])).collect();
            let index = (0..k).map(|i| u(at + 12 * n + 4 * i) as usize).collect();
            at += 12 * n + 4 * k;
            Mesh { part, points, index }
        })
        .collect();
    assert_eq!(at, b.len());
    Scene { road: [f(24), f(32)], meshes }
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
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/altyapi/sebeke.dxf")).unwrap().0;
    let mut s = json!({ "ground": { "kind": "points", "layer": null } });
    s.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    let r = w.terrain().update(&serde_json::from_value(s).unwrap());
    assert!(r.surface.is_some());
    w
}

#[test]
fn nothing_without_a_surface() {
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/altyapi/sebeke.dxf")).unwrap().0;
    assert!(w.scene(None, None).is_empty());
}

#[test]
fn ground_and_level() {
    let s = decode(&open(json!({ "reference": { "kind": "level", "z": 99.0 } })).scene(None, None));
    let g = part(&s, 0);
    assert!((plan(g) - 300.0 * 180.0).abs() < 1e-3);
    assert!(g.points.iter().all(|p| (p[2] - ground(p[0], p[1])).abs() < 1e-4));
    assert!((plan(part(&s, 1)) - 300.0 * 180.0).abs() < 1e-3);
    assert_eq!((s.road[1], s.meshes.len()), (0.0, 2));
    // sınırı olan kot yalnız sınırın içidir; L biçimli
    let l: Vec<[f64; 2]> =
        [[0.0, 0.0], [60.0, 0.0], [60.0, 20.0], [20.0, 20.0], [20.0, 50.0], [0.0, 50.0]].map(|p| [p[0] + X, p[1] + Y]).into();
    let s = decode(&open(json!({ "reference": { "kind": "level", "z": 99.0 }, "boundary": l })).scene(None, None));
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
        let s = decode(&w.scene(None, None));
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
    let of = |visible: Vec<bool>| decode(&w.scene(Some(&visible), None));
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
    let s = decode(&w.scene(None, Some(&settings)));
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
