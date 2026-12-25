//! Çizim ve değiştirme testlerinin ortak işlevleri.
#![allow(dead_code)]

use pegax_edit::{blank, Editor, Fault, Request};
use serde_json::{json, Value};

pub type P2 = [f64; 2];

pub fn call(e: &mut Editor, v: Value) -> Result<Value, Fault> {
    let r: Request = serde_json::from_value(v.clone()).unwrap_or_else(|x| panic!("{x}: {v}"));
    e.call(r)
}
pub fn new() -> Editor {
    Editor::new(blank()).0
}
pub fn living(e: &mut Editor) -> Vec<u32> {
    serde_json::from_value(call(e, json!({"cmd": "all", "visible": []})).unwrap()).unwrap()
}
/// Önizler, sonra uygular: ikisinin çizgileri bire bir aynı olmalı, önizleme iz bırakmamalı. Yaşayan yeni nesneler döner.
pub fn run(e: &mut Editor, v: Value) -> Result<Vec<u32>, Fault> {
    let n = e.doc().entities.len() as u32;
    let state = call(e, json!({"cmd": "state"})).unwrap();
    let shown = call(e, json!({"cmd": "preview", "request": v}));
    assert_eq!(e.doc().entities.len() as u32, n);
    assert_eq!(call(e, json!({"cmd": "state"})).unwrap(), state);
    let done = call(e, v.clone());
    assert_eq!(shown.is_ok(), done.is_ok(), "{v}");
    let done = done?;
    if done.get("gaps").is_some() {
        return Ok(vec![]);
    }
    let made: Vec<u32> = living(e).into_iter().filter(|i| *i >= n).collect();
    let lines = call(e, json!({"cmd": "outline", "ids": made})).unwrap();
    let shown = &shown.unwrap()["lines"];
    assert!(shown == &lines, "{v}\n{shown}\n{lines}");
    Ok(made)
}
pub fn add(e: &mut Editor, shape: Value) -> u32 {
    run(e, json!({"cmd": "add", "shapes": [shape], "layer": "A"})).unwrap()[0]
}
pub fn path(points: &[P2], closed: bool) -> Value {
    json!({"kind": "path", "closed": closed, "points": points.iter().map(|p| [p[0], p[1], 0.0, 0.0]).collect::<Vec<_>>()})
}
pub fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}
pub fn info(e: &mut Editor, id: u32) -> Value {
    call(e, json!({"cmd": "info", "ids": [id]})).unwrap()
}
pub fn outline(e: &mut Editor, id: u32) -> Vec<P2> {
    let v = call(e, json!({"cmd": "outline", "ids": [id]})).unwrap();
    v.as_array().unwrap().iter().flat_map(|l| l.as_array().unwrap()).map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect()
}
