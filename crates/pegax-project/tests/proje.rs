//! Proje dosyası: gidiş–dönüş, taşınan klasör, değişen çizim, bozuk dosya.

#![recursion_limit = "256"]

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
    Origin { path: gone(), stamp: Stamp::of(b"a"), layers, changes: Default::default() }
}
fn state(settings: serde_json::Value, visible: Vec<bool>) -> State {
    State { crs: 5254, visible, terrain_open: true, terrain: Some(serde_json::from_value(settings).unwrap()), modules: modules() }
}
/// Öteki çalışmaların bütün alanları dolu ayarları.
fn modules() -> Modules {
    let plot = json!({
        "paper": "A1", "landscape": false, "scale": 500.0, "split": "grid", "center": [1.0 / 3.0, 2.5], "grid": false, "pointLabels": true,
        "black": true, "tone": "gray", "pens": [{ "color": "#ff0000", "layer": "", "width": 0.35, "ink": "" }], "terrain": false, "key": false, "lineWidth": 0.25, "profileScale": 2000.0, "profileHeight": 200.0, "crossScale": 100.0, "hidden": ["ESYUKSELTI"],
        "template": {
            "name": "Müşteri A", "kind": "road", "version": 3, "paper": "A3", "landscape": true, "scale": 100.0, "title": "km {KM}", "note": "Ölçek {OLCEK}",
            "boxes": ["KAZI A = {KAZI_ALANI} m²"], "ground": true, "design": true, "hatch": false, "slopes": true, "feet": false, "decimal": ",",
            "bands": [{
                "title": "Zemin kotu", "value": "{ZEMIN_KOTU}", "format": "0.00", "feet": true, "text": 2.0, "vertical": true, "height": 11.0, "layer": "KESIT_BANT",
                "breaks": true, "toes": false, "ground": true, "every": 5.0,
            }],
            "block": { "size": [180.0, 20.0], "lines": [[[0.0, 0.0], [180.0, 0.0]]], "texts": [[[1.0, 2.0], "{PAFTA_NO}", 2.5, 0.0]] },
        },
        "project": "İş", "title": "Vaziyet", "owner": "İdare", "drawn": "A", "checked": "B", "approved": "C", "date": "1.2.2026"
    });
    let survey = json!({
        "book": "K A 1 2 3\nD A 1.5\n", "angle": "degree", "direction": 7.5, "distance": 2.0, "distancePpm": 3.0, "centering": 1.0 / 3.0,
        "refraction": 0.142, "scale": -12.3, "route": "A B", "back": "C", "ahead": "D",
        "format": { "separator": "semicolon", "columns": ["name", "north", "east", "z", "code", "lat", "lon", "height", "note", "source", "skip"], "skip": 2, "decimals": 4, "decimal": "comma", "encoding": "windows1254" },
        "geoid": false, "average": false, "pairs": "A 1 2 3 4", "affine": true, "layer": "ÖLÇÜ"
    });
    let cadastre = json!({
        "parcels": "PARSEL", "names": "PARSEL_NO", "network": true, "titles": "101/5 1250.5 terk=10 muaf", "accuracy": 0.21, "zone": "ALAN", "margin": 1.0 / 3.0,
        "public": ["YOL", "PARK"], "site": "SINIR", "plots": "İMAR", "plotNames": "İMAR_NO", "limit": 40.5, "lots": "101/5 1/1 20"
    });
    let gravity = |z: f64| {
        json!({
            "layer": "KANAL", "names": "KANAL_NO", "spacing": 60.5, "sizes": "300 400", "fill": 55.5, "speed": [0.4, 3.3], "cover": z, "depth": 5.5, "n": 0.011,
            "slopes": [3.3, 1.0 / 0.03], "population": 1234.5, "perHead": 110.1, "industry": 1.1, "area": 2.2, "rain": "5 120", "entry": 7.5,
            "runoff": 0.7, "basins": "HAVZA", "side": 0.35, "bed": 0.15, "along": 3.3, "width": 0.9, "sand": 0.25, "rock": 2.2, "shore": 1.3, "paving": 0.4,
            "outer": 1.13, "drop": 0.02, "crossings": [{ "layer": "SU", "d": 110.5, "cover": 1.0 / 3.0 }], "clear": 0.35, "agreed": { "cut": 1.0 / 3.0 },
            "nodes": [{ "at": [465436.8261234567, 1e-7], "ground": 0.1 + 0.2, "load": null, "outlet": true, "head": 5.5, "invert": 1.0 / 3.0 }],
            "pipes": [{ "at": [1.0 / 3.0, 2.0], "d": 300.5, "slope": null, "pump": [10.5, 1.0 / 3.0], "reverse": true }]
        })
    };
    let g = gravity(1.0);
    let water = json!({
        "layer": "SU", "names": "SU_NO", "sizes": "100 200", "darcy": true, "rough": 0.15, "population": 99.5, "perHead": 130.0, "peak": 1.75,
        "pressure": [25.5, 55.5], "speed": 1.5, "cover": 1.1, "side": 0.4, "bed": 0.2, "nodes": g["nodes"], "pipes": g["pipes"]
    });
    let utility = json!({ "sewer": g, "storm": gravity(2.0), "water": water });
    let junction = json!({
        "layer": "YOL", "half": 3.25, "radius": 12.5, "reach": 22.2, "outer": 1.0 / 0.055, "ring": 6.5, "apron": 1.5, "entry": 21.5, "exit": 26.5,
        "splitter": [2.5, 13.3], "leftHand": true, "speed": 70.5, "gap": 6.5,
        "junctions": [{
            "at": [465436.8261234567, 1e-7], "kind": "round", "outer": 1.0 / 0.07,
            "arms": [{ "dir": 1.0 / 3.0, "left": 4.1, "right": null, "radius": 7.7, "yields": true }]
        }]
    });
    let ring = json!([[465436.8261234567, 1e-7], [1.0 / 3.0, 2.0], [3.0, 5.5]]);
    let area = json!({ "name": "128/4", "ring": ring });
    let volume = json!({ "reference": true, "level": 1.0 / 3.0, "area": area, "step": 12.5, "section": 4204429.105 });
    let pit = json!({
        "foundation": area, "parcel": area, "level": 919.1, "lean": 0.15, "gap": 1.1, "slope": 0.75, "berm": false, "bermHeight": 3.1, "bermWidth": 1.7,
        "upper": 1.3, "borehole": "SK-1", "soils": [{ "name": "Kaya", "to": 2.7, "swell": 1.45 }], "sections": [1.0 / 3.0, null], "interval": 7.5
    });
    let pads = json!([{ "name": "P1", "ring": ring, "z": 101.1, "fall": 270.0 }]);
    let grading = json!({
        "pads": pads, "parcel": area, "cut": 1.1, "fill": 1.7, "drain": 1.5, "gate": [1.0 / 3.0, 7.0], "section": 0.1, "excavators": 2.0, "rate": 85.0,
        "hours": 9.0, "capacity": 16.0, "swell": 1.3, "fixed": 7.0, "speed": 18.0, "alternatives": [{ "name": "A", "pads": pads }]
    });
    let slope = |m: f64| {
        json!({
            "slope": m, "benchHeight": 6.0, "benchWidth": 3.0, "benchGrade": 4.0,
            "rows": [{ "slope": 0.5, "height": 2.0, "width": 0.0, "grade": 0.0 }, { "slope": 0.0, "height": 0.0, "width": 1.5, "grade": -3.0 }]
        })
    };
    let dug = json!({
        "name": "128/4", "kind": "foundation", "ring": ring, "level": 919.1, "fall": 90.0, "drain": 0.5, "lean": 0.1, "gap": 0.5, "path": [[1.0, 2.0, 1.0 / 3.0]],
        "width": 0.8, "slope": 0.5, "fillSlope": 1.5, "benchHeight": 3.0, "benchWidth": 1.5, "rules": [slope_rule()],
        "edges": [{ "edge": 1, "slope": 0.25, "benchHeight": 2.0, "benchWidth": 1.0, "shored": true, "vertical": false }],
        "steps": [{ "ring": ring, "level": 918.1 }], "ramps": [{ "edge": 2, "at": 0.5, "width": 4.0, "grade": 15.0, "turn": -30.0 }],
        "levels": [919.5, null, 1.0 / 3.0, 920.0], "widths": [3.5, 1.0 / 3.0], "cutShape": slope(1.25), "fillShape": null,
        "right": { "cut": null, "fill": slope(1.75) }
    });
    let dig = json!({
        "stages": [{ "name": "Temeller", "backfill": false, "areas": [dug],
            "roads": [{ "road": 2, "from": 100.0, "to": null, "width": 9.5, "depth": 0.6, "cut": 1.0, "fill": 1.5 }] }],
        "parcel": area, "soils": [{ "name": "Kaya", "to": null, "swell": 1.45 }], "strata": [{ "name": "Kaya", "depth": 2.5, "surface": null }], "surface": 7,
        "section": [[1.0 / 3.0, 2.0], [3.0, 4.0]], "interval": 7.5, "layer": "BLOK", "prefix": "TK", "measured": 3, "applied": 4
    });
    let styles = json!({
        "texts": [{ "name": "YAZI", "font": "arial.ttf", "big_font": "", "height": 0.0, "width": 1.0 / 3.0, "oblique": 15.0, "flags": 0, "generation": 0 }],
        "dims": [{
            "name": "ARAZİ", "scale": 500.0, "tip": "dot", "tipSize": 1.1, "height": 2.2, "gap": 0.7, "beyond": 1.2, "offset": 0.5, "digits": 3, "angleDigits": 2,
            "unit": "cm", "suffix": true, "angleUnit": "dms", "tolerance": [0.02, 0.1 + 0.2], "flat": true, "ground": true, "comma": true, "color": 1,
            "textColor": 3, "textStyle": "YAZI"
        }],
        "labels": [{ "name": "Kot", "target": "point", "form": "{kot:3}", "digits": 1, "height": 1.8, "layer": "KOT", "textStyle": "YAZI", "d": [1.5, -0.5] }],
        "auto": [{ "style": "Kot", "layer": "NOKTA" }], "scale": 500.0
    });
    let setup = json!({ "name": "A1 siyah", "paper": "A1", "landscape": false, "tone": "black", "lineWidth": 0.18, "frame": false,
        "pens": [{ "color": "#ff0000", "layer": "YOL_*", "width": 0.5, "ink": "#000000" }] });
    let all = json!({
        "plot": plot, "survey": survey, "cadastre": cadastre, "utility": utility, "junction": junction, "volume": volume, "pit": pit, "grading": grading, "dig": dig,
        "buildings": { "layer": "BINA", "height": 7.5, "floor": 0.1 + 0.2 },
        "views": [{ "name": "Kavşak", "key": "3", "x": 465436.8261234567, "y": 4204429.105, "scale": 1.0 / 3.0, "turn": 0.1 + 0.2, "hidden": ["YOL"] }],
        "queries": [{ "name": "Uzunlar", "text": "uzunluk > 50", "live": true, "color": "#ff8800" }],
        "fences": [{ "name": "128/4", "fence": { "kind": "polygon", "points": [[0.1 + 0.2, 0.0, 0.0], [10.0, 0.0, 1.0 / 3.0], [10.0, 10.0, 0.0]] }, "mode": "clip" }],
        "fence": { "name": "", "fence": { "kind": "circle", "c": [1.0, 2.0], "r": 1.0 / 3.0 }, "mode": "outsideCrossing" },
        "layerStates": [{ "name": "Teslim", "layers": [["YOL", false, { "color": -65536, "lineweight": 50, "linetype": "CENTER", "locked": true, "frozen": false, "plot": false, "transparency": 40, "description": "eksen" }]] }],
        "layerFilters": [{ "name": "Yol", "text": "YOL_*", "states": ["used", "locked"], "linetype": "CENTER", "color": "#ff0000" }],
        "layerGroups": [{ "name": "Kadastro", "layers": ["PARSEL", "ADA"] }],
        "standard": { "name": "Firma", "description": "iç kullanım", "byLayer": true, "layers": [{ "name": "YOL_*", "aliases": ["eksen*"], "color": 255, "linetype": "CENTER", "lineweight": 35, "description": "yol", "kinds": ["Line"] }], "styles": styles },
        "dataFields": ["Malik", "Pafta no"],
        "codeRules": [{ "code": "AĞAÇ", "block": "AGAC_YAPRAKLI" }],
        "angles": { "unit": "degree", "geodetic": false },
        "shifts": [1784],
        "sheets": [{ "name": "Plan", "number": "P-01", "setup": setup, "contents": false,
            "ports": [{ "name": "Kavşak", "frame": [[30.0, 40.0], [130.5, 40.0], [130.5, 1.0 / 3.0 + 100.0]], "view": { "kind": "plan" }, "center": [465436.8261234567, 4204429.105],
                "scale": 500.0, "rot": 0.1 + 0.2, "locked": true, "hidden": ["YOL"], "grid": true, "border": false, "pointLabels": true, "terrain": false },
                { "name": "", "frame": [[0.0, 0.0], [100.0, 0.0], [100.0, 50.0], [0.0, 50.0]], "view": { "kind": "profile", "from": 1.0 / 3.0, "to": 120.5 }, "center": [0.0, 0.0],
                "scale": 1000.0, "rot": 0.0, "locked": false, "hidden": [], "grid": false, "border": true, "pointLabels": false, "terrain": true }],
            "texts": [{ "p": [10.0, 1.0 / 3.0], "text": "{OLCEK}", "h": 2.5, "rot": 90.0 }],
            "tile": { "bounds": [38.0, 29.0, 38.005, 29.005], "neighbors": ["K22", "K23", "L22", "L23"] } }],
        "setups": [setup],
        "references": [{ "id": 3, "path": "/veri/komşu.dwg", "absolute": true, "overlay": true, "visible": false, "crs": 2321, "page": 1,
            "place": [1.0 / 3.0, 0.0, 5.0, 0.0, 0.1 + 0.2, 6.0], "clip": [[0.0, 0.0], [1.0, 0.0], [1.0 / 3.0, 1.0]], "inverse": true, "hidden": ["YOL"], "alpha": 40 }],
        "package": { "name": "Firma", "version": 3 },
        "units": { "length": "cm", "area": "da", "volume": "yd3", "digits": [1, 2, 3, 4] },
        "journal": [{ "at": 1_700_000_000_000u64, "who": "Ölçü ekibi", "cmd": "offset", "count": 2, "name": "yol.pegax" }]
    });
    let m: Modules = serde_json::from_value(all.clone()).unwrap();
    // örnekte unutulan alan kalmasın
    let back = serde_json::to_value(&m).unwrap();
    for (k, v) in all.as_object().unwrap() {
        assert_eq!(&back[k], v, "{k}");
    }
    assert_eq!(back, all);
    m
}
fn slope_rule() -> serde_json::Value {
    json!({ "name": "Kaya", "cut": true, "layer": 1, "height": [3.0, null], "km": [null, 12500.0], "side": 1, "slope": 1.0 / 3.0, "step": 2.0,
        "benchHeight": 8.0, "benchWidth": 3.0, "benchSlope": 2.5 })
}
/// Bütün alanları dolu ayarlar; sayılar kısa ondalıkla yazılamayanlar.
fn full(layer: u32) -> serde_json::Value {
    let (x, z) = (465436.8261234567f64, 0.1 + 0.2);
    let source = json!({ "kind": "triangles", "layer": layer });
    let part = json!({ "kind": "sidewalk", "width": 1.75, "slope": -1.5, "height": 0.15, "depth": 1.0 / 3.0 });
    let side = serde_json::to_value(serde_json::from_value::<pegax_calc::road::Road>(json!({ "start": z })).unwrap()).unwrap();
    json!({
        "ground": source, "breaklines": false, "maxEdge": 1.0 / 3.0, "interval": 0.7, "showTriangles": true, "shade": "aspect", "quality": true,
        "reference": { "kind": "surface", "source": { "kind": "points", "layer": null } },
        "edits": [{ "source": source, "tool": "setZ", "x": x, "y": 1e-7, "z": z }],
        "boundary": [[x, z], [x + 10.0, z], [x, z + 7.5]],
        "section": { "path": [[x, z], [x + 1.0, 4204429.105]], "station": 5e-324, "half": 12.5 },
        "road": {
            "start": 12345.678, "equations": [{ "at": 12400.1, "ahead": 1.0 / 3.0, "decreasing": true }],
            "pis": [{ "x": x, "y": 2.0, "r": null, "ls": null, "ls2": 35.5, "r2": 80.0 / 3.0, "lm": 12.5, "la": 30.1, "e": 6.25, "e2": 1.0 / 3.0 }, { "x": 3.0, "y": 4.0, "r": 100.0 / 7.0, "ls": 0.0, "ls2": null, "r2": null, "lm": null, "la": null, "e": null, "e2": null }],
            "pvis": [{ "s": 0.0, "z": z, "l": null, "k": 1.0 / 3.0, "grade": -2.5 }], "class": "1", "topo": "mountain", "speed": 70.0, "emax": 6.0, "median": 0.0,
            "lanes": 3.5, "shoulder": 1.1, "crossfall": 2.5, "pavement": 0.3, "layerSlope": 1.0 / 3.0,
            "layers": [{ "name": "Aşınma", "thickness": 0.05, "shoulder": true, "extra": 1.0 / 7.0, "density": 2.41 }],
            "laneChanges": [{ "width": [3.3, -0.1], "s0": 12400.0, "s1": 12450.5, "taper": [1.0 / 0.3, null] }], "superelevation": false, "widening": false,
            "ditchDepth": 0.4, "ditchWidth": 0.6, "ditchSlope": 2.0, "cutSlope": 0.75, "fillSlope": 1.75, "cutBenchHeight": 5.1,
            "cutBenchWidth": 3.3, "fillBenchHeight": 6.7, "fillBenchWidth": 4.1, "benchSlope": -2.3, "topsoil": 0.35, "interval": 10.0,
            "compaction": 1.15, "curveCorrection": true, "station": 12.34,
            "strata": [{ "name": "Kaya", "depth": 1.0 / 3.0, "surface": 7 }],
            "slopeRules": [slope_rule()], "limits": [{ "s0": 12400.0, "s1": 12500.5, "side": 1, "distance": 1.0 / 0.07 }], "wallStep": 0.25, "wallMost": 6.0,
            "parts": [[part], []], "types": [{ "name": "Dar", "s0": 12400.0, "s1": 12500.0, "transition": 20.5, "median": 0.1, "lanes": 3.1, "shoulder": 0.3, "parts": [[], [part]] }],
            "fixed": [[12420.0, 1.0 / 3.0]], "links": [{ "road": 2, "end": true, "grade": 12.5 }], "depots": [{ "name": "D1", "s": 12410.0, "volume": -1500.5 }]
        },
        "roadId": 5, "roadName": "Ana yol", "roads": [{ "id": 2, "name": "Yan yol", "road": side }],
        "surfaces": [{ "id": 7, "name": "Kaya üstü", "inputs": [{ "kind": "group", "name": "SONDAJ" }, { "kind": "objects", "group": "*yuzey-7", "zero": true }], "breaklines": false, "breaks": [[[1.0, 2.0, z], [3.0, 4.0, 5.0]]],
            "maxEdge": 12.5, "fit": true, "outer": [[x, z], [x + 1.0, z], [x, 9.0]], "holes": [[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0]]], "hide": [[[4.0, 1.0], [5.0, 1.0], [5.0, 2.0]]] }]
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
    assert_eq!(
        r,
        Restored { visible: vec![false, true], terrain: Some(s), modules: modules(), missing: vec![], changed: false, skipped: 0 }
    );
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
    let file = save(
        &moved.0.join("proje/iş.pegax"),
        &o,
        State { crs: 1, visible: vec![], terrain_open: false, terrain: None, modules: Default::default() },
    )
    .unwrap();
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
    assert!(matches!(Project::parse(text.replace("\"version\": 1", "\"version\": 3").as_bytes()), Err(Error::Newer(3))));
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

/// Düzenleme projeye ve kurtarma kopyasına girer; açılınca çizim, çalışma ve sayılar aynı haldedir.
#[test]
fn edits_travel_with_the_project() {
    use pegax_project::{SaveError, Work};
    let edit = |w: &Work, v: serde_json::Value| w.edit(serde_json::from_value(v).unwrap()).unwrap();
    let d = folder("duzenleme");
    let file = d.0.join("is.pegax");
    let (w, _) = Work::open(sample()).unwrap();
    let ids: Vec<u32> = {
        let e = w.editor();
        (0..e.doc().entities.len() as u32).filter(|i| !e.doc().entities.get(*i as usize).is_hidden()).take(40).collect()
    };
    edit(&w, json!({"cmd": "delete", "ids": ids[..20]}));
    edit(&w, json!({"cmd": "move", "ids": ids[20..], "d": [3, 4], "copy": false}));
    edit(&w, json!({"cmd": "add", "layer": "YENİ KATMAN", "color": null, "shapes": [{"kind": "circle", "c": [1, 2], "r": 3}]}));
    // nesnesine bağlı alan yazısı ve adı değişen katman
    edit(
        &w,
        json!({"cmd": "add", "layer": "YENİ KATMAN", "color": null, "shapes": [{"kind": "path", "closed": true, "points": [[0, 0, 0, 0], [8, 0, 0, 0], [8, 4, 0, 0]]}]}),
    );
    let square = w.editor().doc().entities.len() as u32 - 1;
    edit(&w, json!({"cmd": "label", "ids": [square], "area": true, "height": 1, "digits": 2, "layer": null, "linked": true}));
    edit(&w, json!({"cmd": "hatch", "ids": [square], "style": {"name": "ANSI31"}, "layer": null, "color": null}));
    let source = w.editor().doc().entities.len() as u32 - 1;
    edit(
        &w,
        json!({"cmd": "series", "ids": [source], "path": null, "spec": {"kind": "rect", "rows": 1, "columns": 2, "u": [50, 0], "v": [0, 0]}}),
    );
    let old = w.origin().layers.last().map(|l| l.0.clone()).unwrap();
    let old = if old == "YENİ KATMAN" { w.origin().layers[1].0.clone() } else { old };
    edit(&w, json!({"cmd": "renameLayer", "name": old, "to": "ADI DEĞİŞEN"}));
    let changes = w.origin().changes;
    assert_eq!((changes.fills.len(), changes.series.len()), (1, 1));
    assert_eq!((changes.links.len(), changes.renamed.clone()), (1, vec![(old, "ADI DEĞİŞEN".to_owned())]));
    let layers = w.origin().layers.len();
    let file = pegax_project::save(&file, &w.origin(), state(json!({"ground": {"kind": "none"}}), vec![true; layers])).unwrap();
    // kurtarma kopyası da aynı düzenlemeyi taşır
    let mut r = pegax_project::recovery::Recovery::new(d.0.join("kurtarma"));
    r.write(&w.origin(), None, state(json!({"ground": {"kind": "none"}}), vec![true; layers])).unwrap();
    let copy = r.open(&r.list()[0].id).unwrap();
    for p in [pegax_project::open(&file).unwrap().project, copy.project] {
        let (o, _) = Work::open(sample()).unwrap();
        let got = o.restore(&p);
        assert_eq!((got.changed, got.skipped, got.visible.len()), (false, 0, layers));
        assert_eq!(format!("{:?}", o.origin().changes), format!("{:?}", w.origin().changes));
        assert_eq!(o.editor().counts(), w.editor().counts());
        assert!(o.origin().layers.iter().any(|l| l.0 == "ADI DEĞİŞEN"));
        // bağ açılınca da sürer: nesne ölçeklenince yazı yeni alanı gösterir
        let link = |w: &Work| w.editor().links().iter().next().map(|(id, l)| (*id, l.source)).unwrap();
        let (label, source) = link(&o);
        edit(&o, json!({"cmd": "scale", "ids": [source], "c": [0, 0], "k": 2, "copy": false}));
        let (text, _) = link(&o);
        assert!(text != label);
        let shown = o.edit(serde_json::from_value(json!({"cmd": "info", "ids": [text]})).unwrap()).unwrap();
        assert!(shown["single"]["text"].as_str().unwrap().contains("64"), "{shown}");
        edit(&o, json!({"cmd": "undo"}));
        // kendi dosyasının üstüne yazılmaz
        assert!(matches!(o.save(&sample()), Err(SaveError::InPlace)));
        let out = d.0.join("cikti.ncz");
        o.save(&out).unwrap();
        assert!(pegax_io::read_file(&out).unwrap().entities.iter().any(|e| e.kind() == pegax_model::Kind::Circle));
    }
    // çizim başka bir çizimse silinenler uygulanmaz, eklenenler gelir
    let other = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/sentetik.ncz");
    let (o, _) = Work::open(other).unwrap();
    let got = o.restore(&pegax_project::open(&file).unwrap().project);
    assert_eq!((got.changed, got.skipped), (true, 40));
    assert_eq!((o.origin().changes.removed.len(), o.origin().changes.added.len()), (0, 25));
    // düzenlemesiz proje eski sürümle de açılır
    let version = |o: &Origin| {
        let f = pegax_project::save(&d.0.join("s"), o, state(json!({"ground": {"kind": "none"}}), vec![])).unwrap();
        serde_json::from_slice::<serde_json::Value>(&std::fs::read(f).unwrap()).unwrap()["version"].as_u64().unwrap()
    };
    assert_eq!((version(&Work::open(sample()).unwrap().0.origin()), version(&w.origin())), (1, 2));
}

/// Dosyasız çizim projede bütünüyle durur.
#[test]
fn a_new_drawing_lives_in_the_project() {
    use pegax_project::Work;
    let d = folder("yeni");
    let (w, _) = Work::blank();
    w.edit(
        serde_json::from_value(json!({"cmd": "add", "layer": "A", "color": null, "shapes": [
        {"kind": "point", "p": [0, 0, 10], "name": "1"}, {"kind": "point", "p": [10, 0, 10]}, {"kind": "point", "p": [0, 10, 20]}]}))
        .unwrap(),
    )
    .unwrap();
    let f = pegax_project::save(&d.0.join("y"), &w.origin(), state(json!({"ground": {"kind": "none"}}), vec![])).unwrap();
    let p = pegax_project::open(&f).unwrap();
    assert!(p.blank && p.drawing.is_none());
    let (o, _) = Work::blank();
    assert!(!o.restore(&p.project).changed);
    assert_eq!(o.editor().counts(), w.editor().counts());
    // çizilen noktalar yüzey kaynağıdır; nokta taşınınca yüzey yeniden kurulur
    let c = o.current_terrain().choices();
    let s: Settings = serde_json::from_value(json!({"ground": serde_json::to_value(c[0].source).unwrap()})).unwrap();
    let area = |w: &Work| w.current_terrain().update(&s).surface.map(|s| s.area);
    assert_eq!(area(&o), Some(50.0));
    let id = o.edit(serde_json::from_value(json!({"cmd": "pick", "x": 10, "y": 0, "max": 1, "visible": []})).unwrap()).unwrap();
    o.edit(serde_json::from_value(json!({"cmd": "move", "ids": [id], "d": [10, 0], "copy": false})).unwrap()).unwrap();
    assert_eq!(area(&o), Some(100.0));
    o.edit(serde_json::from_value(json!({"cmd": "undo"})).unwrap()).unwrap();
    assert_eq!(area(&o), Some(50.0));
}
