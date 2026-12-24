//! Proje dosyası: gidiş–dönüş, taşınan klasör, değişen çizim, bozuk dosya.

use pegax_project::*;
use pegax_terrain::{Settings, Source, Terrain};
use serde_json::json;
use std::path::{Path, PathBuf};

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn folder(name: &str) -> Folder {
    let p = std::env::temp_dir().join(format!("pegax-proje-{name}-{}", std::process::id()));
    std::fs::create_dir_all(p.join("çizimler")).unwrap();
    std::fs::create_dir_all(p.join("proje")).unwrap();
    Folder(p)
}
fn load(path: &Path) -> (Terrain, Origin) {
    let (doc, stamp) = Origin::read(path).unwrap();
    let mut d = pegax_model::tessellate(&doc, Default::default());
    let t = Terrain::new(&doc, &mut d);
    (t, Origin::new(path.to_owned(), stamp, &d))
}
fn sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Ucgen_Model.NCZ")
}
/// Olmayan bir çizim; Windows'ta sürücü harfi alır.
fn gone() -> PathBuf {
    std::path::absolute("/veri/a.ncz").unwrap()
}
fn origin(names: &[&str]) -> Origin {
    let layers = names.iter().map(|n| (n.to_string(), true)).collect();
    Origin { path: gone(), stamp: Stamp::of(b"a"), layers }
}
fn state(settings: serde_json::Value, visible: Vec<bool>) -> State {
    State { crs: 5254, visible, terrain_open: true, terrain: Some(serde_json::from_value(settings).unwrap()) }
}
/// Bütün alanları dolu ayarlar; sayılar kısa ondalıkla yazılamayanlar.
fn full(layer: u32) -> serde_json::Value {
    let (x, z) = (465436.8261234567f64, 0.1 + 0.2);
    let source = json!({ "kind": "triangles", "layer": layer });
    json!({
        "ground": source, "breaklines": false, "maxEdge": 1.0 / 3.0, "interval": 0.7, "showTriangles": true, "quality": true,
        "reference": { "kind": "surface", "source": { "kind": "points", "layer": null } },
        "edits": [{ "source": source, "tool": "setZ", "x": x, "y": 1e-7, "z": z }],
        "section": { "path": [[x, z], [x + 1.0, 4204429.105]], "station": 5e-324, "half": 12.5 },
        "road": {
            "start": 12345.678, "equations": [{ "at": 12400.1, "ahead": 1.0 / 3.0, "decreasing": true }],
            "pis": [{ "x": x, "y": 2.0, "r": null, "ls": null, "ls2": 35.5, "r2": 80.0 / 3.0, "lm": 12.5, "la": 30.1, "e": 6.25, "e2": 1.0 / 3.0 }, { "x": 3.0, "y": 4.0, "r": 100.0 / 7.0, "ls": 0.0, "ls2": null, "r2": null, "lm": null, "la": null, "e": null, "e2": null }],
            "pvis": [{ "s": 0.0, "z": z, "l": null }], "class": "1", "topo": "mountain", "speed": 70.0, "emax": 6.0, "median": 0.0,
            "lanes": 3.5, "shoulder": 1.1, "crossfall": 2.5, "pavement": 0.3, "superelevation": false, "widening": false,
            "ditchDepth": 0.4, "ditchWidth": 0.6, "ditchSlope": 2.0, "cutSlope": 0.75, "fillSlope": 1.75, "cutBenchHeight": 5.1,
            "cutBenchWidth": 3.3, "fillBenchHeight": 6.7, "fillBenchWidth": 4.1, "benchSlope": -2.3, "topsoil": 0.35, "interval": 10.0,
            "compaction": 1.15, "curveCorrection": true, "station": 12.34
        }
    })
}

fn plain() -> Settings {
    let mut s = full(1);
    s["reference"] = json!({ "kind": "none" });
    serde_json::from_value(s).unwrap()
}

/// Ayarların her alanı bit bit geri gelir; hiçbir alan sessizce düşmez.
#[test]
fn every_setting_survives() {
    let dir = folder("alanlar");
    let o = origin(&["0", "YOL"]);
    let s: Settings = serde_json::from_value(full(1)).unwrap();
    // örnekte unutulan ya da yazılmayan alan burada görülür
    assert_eq!(serde_json::to_value(&s).unwrap(), full(1));
    let file = save(&dir.0.join("a.pegax"), &o, state(full(1), vec![false, true])).unwrap();
    let p = open(&file).unwrap();
    assert_eq!((p.drawing, PathBuf::from(p.wanted), p.project.crs, p.project.terrain_open), (None, gone(), 5254, true));
    let r = p.project.restore(&o);
    assert_eq!(r, Restored { visible: vec![false, true], terrain: Some(s), missing: vec![], changed: false });
}

/// Gerçek çizim, düzeltme ve yol: yeniden açılınca hesap aynı sonucu verir.
#[test]
fn work_continues_with_the_same_results() {
    let dir = folder("hesap");
    let drawing = dir.0.join("çizimler/Ucgen.NCZ");
    std::fs::copy(sample(), &drawing).unwrap();
    let (t, o) = load(&drawing);
    let ground = t.choices().iter().find(|c| matches!(c.source, Source::Triangles { .. })).unwrap().source;
    t.update(&Settings { ground, ..Default::default() });
    let b = t.overlay().bounds;
    let [x, y] = [(b.min[0] + b.max[0]) / 2.0, (b.min[1] + b.max[1]) / 2.0];
    let v = t.pick(pegax_terrain::Tool::SetZ, x, y, 1e6).unwrap();
    let s = json!({
        "ground": ground, "edits": [{ "source": ground, "tool": "setZ", "x": v.x, "y": v.y, "z": v.z + 1.0 / 3.0 }],
        "road": { "pis": [{ "x": x - 10.0 / 3.0, "y": y }, { "x": x + 10.0, "y": y + 0.1 }] }
    });
    let before = t.update(&serde_json::from_value(s.clone()).unwrap());
    assert!(before.skipped_edits.is_empty() && before.road.as_ref().unwrap().problems.is_empty());
    let file = save(&dir.0.join("proje/iş"), &o, state(s, vec![true; o.layers.len()])).unwrap();
    assert_eq!(file.file_name().unwrap(), "iş.pegax");

    // klasör bütünüyle taşınır: eski yerdeki çizim yok, projeye göre olan bulunur
    let moved = folder("tasinan");
    std::fs::remove_dir_all(&moved.0).unwrap();
    std::fs::rename(&dir.0, &moved.0).unwrap();
    let p = open(&moved.0.join("proje/iş.pegax")).unwrap();
    let found = p.drawing.unwrap();
    assert_eq!(found, moved.0.join("çizimler/Ucgen.NCZ"));
    let (t, o) = load(&found);
    let r = p.project.restore(&o);
    assert!(!r.changed && r.missing.is_empty());
    assert_eq!(t.update(&r.terrain.unwrap()), before);

    // yalnız proje taşınır: çizim kayıttaki yerinde bulunur
    let file = save(&moved.0.join("proje/iş.pegax"), &o, State { crs: 1, visible: vec![], terrain_open: false, terrain: None }).unwrap();
    let alone = folder("yalniz");
    let target = alone.0.join("proje/derin.pegax");
    std::fs::copy(file, &target).unwrap();
    assert_eq!(open(&target).unwrap().drawing.unwrap(), found);

    // çizimin içeriği değişir
    let mut bytes = std::fs::read(&found).unwrap();
    *bytes.last_mut().unwrap() ^= 1;
    assert_ne!(Stamp::of(&bytes), o.stamp);
    assert_eq!(Stamp::of(&bytes).size, o.stamp.size);
    // çizim yoksa bildirilir
    std::fs::remove_file(&found).unwrap();
    assert_eq!(open(&target).unwrap().drawing, None);
}

/// Katman sırası değişince ada göre bulunur; silinen katmana bağlı olanlar düşer ve bildirilir.
#[test]
fn layers_are_found_by_name() {
    let dir = folder("katman");
    let mut s = full(1);
    s["reference"]["source"] = json!({ "kind": "points", "layer": 2 });
    let file = save(&dir.0.join("a.pegax"), &origin(&["0", "YOL", "KOT"]), state(s, vec![true, false, true])).unwrap();
    let p = open(&file).unwrap().project;
    let mut o = origin(&["KOT", "YENİ", "0", "YOL"]);
    o.layers[1].1 = false;
    o.stamp = Stamp::of(b"b");
    let r = p.restore(&o);
    assert_eq!((r.visible, r.missing.len(), r.changed), (vec![true, false, true, false], 0, true));
    let t = serde_json::to_value(r.terrain.unwrap()).unwrap();
    assert_eq!(
        (&t["ground"]["layer"], &t["edits"][0]["source"]["layer"], &t["reference"]["source"]["layer"]),
        (&json!(3), &json!(3), &json!(0))
    );

    // karşılaştırma yokken de düzeltmenin katmanı bir kez eşlenir
    let file = save(&dir.0.join("b.pegax"), &origin(&["0", "YOL"]), State { terrain: Some(plain()), ..state(full(1), vec![]) }).unwrap();
    let t = open(&file).unwrap().project.restore(&o).terrain.unwrap();
    assert_eq!((t.ground, t.edits[0].source), (Source::Triangles { layer: Some(3) }, Source::Triangles { layer: Some(3) }));

    let r = p.restore(&origin(&["0", "KOT"]));
    assert_eq!(r.missing, ["YOL"]);
    let t = r.terrain.unwrap();
    assert!(t.ground == Source::None && t.edits.is_empty() && t.road.is_some());
    assert_eq!(serde_json::to_value(t.reference).unwrap()["source"]["layer"], 1);
}

#[test]
fn bad_files_are_refused() {
    let dir = folder("bozuk");
    let file = save(&dir.0.join("a.pegax"), &origin(&["0"]), state(full(0), vec![true])).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    for bad in ["", "{}", "AC1015", &text[..text.len() / 2], &text.replace("PegaXCad+", "Baska")] {
        assert!(matches!(Project::parse(bad.as_bytes()), Err(Error::Corrupt(_))), "{bad:.20}");
    }
    assert!(matches!(Project::parse(text.replace("\"version\": 1", "\"version\": 2").as_bytes()), Err(Error::Newer(2))));
    // bilinmeyen alan (aynı sürümün sonraki eklemesi) okumayı bozmaz
    assert!(Project::parse(text.replacen('{', "{\"yeni\": 1,", 1).as_bytes()).is_ok());
    assert!(matches!(open(&dir.0.join("yok.pegax")), Err(Error::Io(_))));
    // yazılamayan yere kayıt hata verir, eski dosya durur
    assert!(save(&dir.0.join("yok/a.pegax"), &origin(&["0"]), state(full(0), vec![true])).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
}

/// Özetin hesabı değişirse kayıtlı bütün projeler çizimini değişmiş sanır.
#[test]
fn stamps_never_change() {
    let of = |n: u8| Stamp::of(&(0..n).collect::<Vec<_>>()).hash;
    assert_eq!([of(0), of(8), of(21)], ["90c036fbf5ec77a9", "5a1592820ca94f1e", "5465e9f53dfabd5f"]);
}
