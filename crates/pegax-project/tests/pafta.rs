//! Pafta ve çıktı (Bölüm 11). Ölçüler, yazılan sayfa piksele çevrilip kâğıt üstünde ölçülür.

use image::GenericImageView;
use pegax_crs::by_epsg;
use pegax_project::{Task, Work};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const O: [f64; 2] = [486_000.0, 4_205_000.0];

fn run(w: &Work, job: Value) -> Result<Value, &'static str> {
    let task: Task = serde_json::from_value(json!({ "module": "sheets", "job": job })).unwrap();
    w.run(task).map_err(|e| e.code)
}
fn edit(w: &Work, v: Value) -> Value {
    w.edit(serde_json::from_value(v).unwrap()).unwrap()
}
fn line(w: &Work, a: [f64; 2], b: [f64; 2], layer: &str) {
    let p = json!([[a[0], a[1], 0, 0], [b[0], b[1], 0, 0]]);
    edit(w, json!({ "cmd": "add", "shapes": [{ "kind": "path", "points": p }], "layer": layer }));
}
fn words() -> Value {
    let names = "project title owner drawn checked approved date scale system sheet key north profile cross horizontal vertical station ground design formation difference grade curves offset cut fill strip";
    let mut m: serde_json::Map<String, Value> = names.split(' ').map(|k| (k.to_owned(), json!(k))).collect();
    m.insert("decimal".into(), json!(","));
    m.insert("systemName".into(), json!("TUREF"));
    Value::Object(m)
}
fn set(list: &[Value]) -> Value {
    json!({ "list": list, "settings": { "project": "Deneme", "title": "Pafta {PAFTA_NO} {OLCEK}" }, "words": words(), "crs": 5254 })
}
fn frame(x0: f64, y0: f64, x1: f64, y1: f64) -> Value {
    json!([[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
}
fn plan(frame: Value, center: [f64; 2], scale: f64) -> Value {
    json!({ "frame": frame, "center": center, "scale": scale, "border": false })
}
fn sheet(name: &str, ports: Value) -> Value {
    json!({ "name": name, "setup": { "paper": "A4", "frame": false }, "ports": ports })
}
struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("pegax-pafta-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
    fn at(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
/// Yazar ve bitmesini bekler; son durum.
fn write(w: &Work, set: Value, which: &[usize], format: &str, path: &Path, dpi: f64) -> Value {
    run(w, json!({ "do": "write", "set": set, "which": which, "format": format, "path": path, "dpi": dpi })).unwrap();
    wait(w)
}
fn wait(w: &Work) -> Value {
    for _ in 0..6000 {
        let s = run(w, json!({ "do": "status" })).unwrap();
        if s["running"] == false {
            return s;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("bitmedi");
}
/// Kâğıttaki kutuda (mm, sol alttan) koyu piksellerin sınırı, mm.
fn ink(img: &image::DynamicImage, dpi: f64, [x0, y0, x1, y1]: [f64; 4]) -> [f64; 4] {
    let (k, h) = (dpi / 25.4, f64::from(img.height()));
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for y in (h - y1 * k) as u32..(h - y0 * k) as u32 {
        for x in (x0 * k) as u32..(x1 * k) as u32 {
            if img.get_pixel(x, y).0[0] < 128 {
                let (x, y) = (f64::from(x), f64::from(y));
                b = [b[0].min(x / k), b[1].min((h - y - 1.0) / k), b[2].max((x + 1.0) / k), b[3].max((h - y) / k)];
            }
        }
    }
    b
}
fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// T11.01 ve T11.02: aynı paftada 1/1000 ve 1/500 penceresi.
#[test]
fn sizes_on_paper() {
    let dir = Dir::new("olcu");
    let w = Work::blank().0;
    let note = |job: Value| edit(&w, json!({ "cmd": "note", "job": job }));
    note(json!({ "op": "line", "p": O, "height": 2.5, "rot": 0, "text": "HHH", "align": [0, 0], "style": null, "layer": null }));
    note(json!({ "op": "paper", "ids": [0], "on": true }));
    line(&w, [O[0] - 20.0, O[1] - 20.0], [O[0] + 80.0, O[1] - 20.0], "0");
    let c = [O[0] + 30.0, O[1]];
    let l = sheet(
        "Ölçü",
        json!([plan(frame(25.0, 40.0, 145.0, 120.0), c, 1000.0), plan(frame(150.0, 40.0, 285.0, 120.0), [O[0] + 5.0, O[1]], 500.0)]),
    );
    let to = dir.at("olcu.png");
    let s = write(&w, set(&[l]), &[0], "png", &to, 1200.0);
    assert_eq!((&s["errors"], &s["done"]), (&json!([]), &json!(1)));
    let img = image::open(&to).unwrap();
    for (name, x, y, k) in [("1/1000", 85.0, 80.0, 1000.0), ("1/500", 217.5, 80.0, 500.0)] {
        // yazının tabanı pencerenin ortasındadır
        let at = x + (O[0] - if k == 1000.0 { c[0] } else { O[0] + 5.0 }) * 1000.0 / k;
        let b = ink(&img, 1200.0, [at - 1.0, y - 2.0, at + 12.0, y + 6.0]);
        println!("T11.01 {name}: {:.3} mm", b[3] - b[1]);
        assert!((b[3] - b[1] - 2.5).abs() <= 0.05, "{name} {b:?}");
    }
    let b = ink(&img, 1200.0, [26.0, 55.0, 144.0, 65.0]);
    println!("T11.02 100 m: {:.3} mm", b[2] - b[0]);
    // çizginin iki ucunda yarım kalınlık (yuvarlak uç) vardır
    assert!((b[2] - b[0] - 0.13 - 100.0).abs() <= 0.1, "{b:?}");
}

/// T11.03: 100 pafta arka planda; o sırada çizilir.
#[test]
fn a_hundred_sheets_in_the_background() {
    let dir = Dir::new("toplu");
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata");
    // Türkçe harfler dosya adında ayrık yazılmış olabilir
    let named = |e: &std::fs::DirEntry| e.file_name().to_string_lossy().starts_with("E_T");
    let file = std::fs::read_dir(folder).unwrap().map(Result::unwrap).find(named).unwrap().path();
    let w = Work::open(file).unwrap().0;
    let b = w.drawing().view_box();
    let mut list: Vec<Value> = (0..100)
        .map(|i| {
            let t = f64::from(i) / 100.0;
            let c = [b.min[0] + (b.max[0] - b.min[0]) * t, (b.min[1] + b.max[1]) / 2.0];
            json!({ "name": format!("Pafta {i}"), "ports": [{ "name": "Plan", "frame": frame(25.0, 40.0, 400.0, 285.0), "center": c, "scale": 1000.0 }] })
        })
        .collect();
    // yolu olmayan çizimde boy kesit: hata raporuna girer, ötekiler sürer
    list[7]["ports"][0]["view"] = json!({ "kind": "profile", "from": 0, "to": 100 });
    let path = dir.at("set.pdf");
    let all: Vec<usize> = (0..100).collect();
    let t = Instant::now();
    run(&w, json!({ "do": "write", "set": set(&list), "which": all, "format": "pdf", "path": path })).unwrap();
    let start = t.elapsed();
    assert_eq!(run(&w, json!({ "do": "write", "set": set(&list), "which": [0], "format": "pdf", "path": path })), Err("plot_busy"));
    let (mut worst, mut n) = (Duration::ZERO, 0);
    while run(&w, json!({ "do": "status" })).unwrap()["running"] == true {
        let one = Instant::now();
        line(&w, [0.0; 2], [1.0; 2], "0");
        worst = worst.max(one.elapsed());
        n += 1;
        std::thread::sleep(Duration::from_millis(5));
    }
    let s = wait(&w);
    println!("T11.03 başlatma {start:?}, bütünü {:?}, o sırada {n} düzenlemenin en uzunu {worst:?}", t.elapsed());
    assert!(n > 0 && worst < Duration::from_millis(200));
    assert_eq!((&s["done"], &s["errors"][0]["code"], s["errors"].as_array().unwrap().len()), (&json!(100), &json!("plot_road"), 1));
    let pdf = std::fs::read(&path).unwrap();
    assert!(text(&pdf).contains("/Count 99"));
    // iptal
    run(&w, json!({ "do": "write", "set": set(&list), "which": all, "format": "pdf", "path": dir.at("iptal.pdf") })).unwrap();
    run(&w, json!({ "do": "cancel" })).unwrap();
    let s = wait(&w);
    assert!(s["cancelled"] == true && !dir.at("iptal.pdf").exists());
}

/// T11.04: GeoPDF'teki enlem ve boylam, pencerenin köşelerini 1 cm içinde verir.
#[test]
fn geo_pdf_corners() {
    let dir = Dir::new("geo");
    let w = Work::blank().0;
    let l = json!({ "name": "Geo", "setup": { "paper": "A4" }, "ports": [{ "frame": frame(30.0, 50.0, 230.0, 150.0), "center": O, "scale": 1000.0, "rot": 20.0 }] });
    let path = dir.at("geo.pdf");
    write(&w, set(&[l]), &[0], "pdf", &path, 0.0);
    let t = text(&std::fs::read(&path).unwrap());
    let list = |k: &str| -> Vec<f64> {
        let a = t.find(k).unwrap() + k.len();
        t[a..].trim_start_matches([' ', '[']).split(']').next().unwrap().split_whitespace().map(|v| v.parse().unwrap()).collect()
    };
    let (g, l) = (list("/GPTS"), list("/LPTS"));
    let c = by_epsg(5254).unwrap();
    let (s, k) = 20f64.to_radians().sin_cos();
    let mut worst = 0.0f64;
    for (g, l) in g.chunks(2).zip(l.chunks(2)) {
        let (x, y) = ((l[0] - 0.5) * 200.0, (l[1] - 0.5) * 100.0);
        let want = [O[0] + x * k - y * s, O[1] + x * s + y * k];
        let p = c.forward(g[0], g[1]);
        worst = worst.max((p[0] - want[0]).hypot(p[1] - want[1]));
    }
    println!("T11.04 en büyük fark {worst:.2e} m");
    assert!(g.len() == 8 && worst < 0.01 && t.contains("/EPSG 5254"));
}

/// T11.06, T11.07, T11.12: çokgen pencere, gizli katman, antet alanları, içindekiler, yer imleri ve katmanlar.
#[test]
fn windows_fields_and_marks() {
    let dir = Dir::new("alan");
    let w = Work::blank().0;
    for (y, layer) in [(0.0, "YOL"), (10.0, "GİZLİ")] {
        line(&w, [O[0] - 100.0, O[1] + y], [O[0] + 100.0, O[1] + y], layer);
    }
    let mut l = sheet("Kavşak", json!([plan(json!([[30, 40], [130, 40], [80, 140]]), O, 1000.0)]));
    l["ports"][0]["name"] = json!("Ayrıntı");
    l["ports"][0]["hidden"] = json!(["GİZLİ"]);
    let key = json!({ "name": "İçindekiler", "number": "0", "contents": true, "setup": { "paper": "A4" } });
    let list = [l.clone(), key];
    write(&w, set(&list), &[0], "png", &dir.at("a.png"), 300.0);
    let img = image::open(dir.at("a.png")).unwrap();
    // üçgenin yarı yüksekliğinde (y = 90) eni 50 mm'dir
    let b = ink(&img, 300.0, [21.0, 35.0, 200.0, 190.0]);
    assert!((b[0] - 55.0).abs() < 0.2 && (b[2] - 105.0).abs() < 0.2 && b[3] - b[1] < 0.5, "{b:?}");
    let s = write(&w, set(&list), &[0, 1], "pdf", &dir.at("set.pdf"), 0.0);
    assert_eq!(s["files"].as_array().unwrap().len(), 1);
    let t = text(&std::fs::read(dir.at("set.pdf")).unwrap());
    assert!(t.contains("/Outlines") && t.contains("/OCProperties") && t.contains("/ToUnicode"));
    assert_eq!(t.matches("/Title").count(), 1 + 3, "belge, iki pafta, bir pencere");
    // sayfa ayarı: siyah tonda renkli çizgi kalmaz
    let mut tone = l;
    tone["setup"]["pens"] = json!([{ "layer": "YOL", "width": 2.0, "ink": "#ff0000" }]);
    tone["setup"]["tone"] = json!("color");
    let colors = |l: &Value| {
        write(&w, set(std::slice::from_ref(l)), &[0], "png", &dir.at("r.png"), 300.0);
        let img = image::open(dir.at("r.png")).unwrap();
        let own: Vec<_> = img.pixels().filter(|p| p.2 .0[..3] != [255; 3]).collect();
        let rows: std::collections::BTreeSet<u32> = own.iter().map(|p| p.1).collect();
        (own.iter().any(|p| p.2 .0[0] > 200 && p.2 .0[1] < 60), rows.len() as f64 * 25.4 / 300.0)
    };
    let (red, thick) = colors(&tone);
    assert!(red && (thick - 2.0).abs() < 0.2, "{thick}");
    tone["setup"]["tone"] = json!("black");
    assert!(!colors(&tone).0);
}

/// T11.08: bölümleme.
#[test]
fn national_sheets() {
    let w = Work::blank().0;
    let area = [O[0], O[1], O[0] + 1200.0, O[1] + 900.0];
    let v = run(&w, json!({ "do": "tiles", "area": area, "scale": 1000, "setup": {}, "crs": 5254 })).unwrap();
    let c = by_epsg(5254).unwrap();
    let list = v.as_array().unwrap();
    assert!(list.len() >= 4);
    for l in list {
        // pencerenin köşeleri, coğrafi köşelerin izdüşümüdür
        let (b, p) = (&l["tile"]["bounds"], &l["ports"][0]);
        let n = |v: &Value| v.as_f64().unwrap();
        let f: Vec<[f64; 2]> = p["frame"].as_array().unwrap().iter().map(|q| [n(&q[0]), n(&q[1])]).collect();
        let world = |k: usize| {
            let mid = |i: usize| (f.iter().map(|p| p[i]).fold(f64::MAX, f64::min) + f.iter().map(|p| p[i]).fold(f64::MIN, f64::max)) / 2.0;
            [n(&p["center"][0]) + f[k][0] - mid(0), n(&p["center"][1]) + f[k][1] - mid(1)]
        };
        let geo = [(0, 1), (0, 3), (2, 3), (2, 1)];
        for (k, (la, lo)) in geo.into_iter().enumerate() {
            let (q, t) = (world(k), c.forward(n(&b[la]), n(&b[lo])));
            assert!((q[0] - t[0]).hypot(q[1] - t[1]) < 1e-3);
        }
        // komşu, karşı kenarda beni gösterir
        let east = list.iter().find(|m| m["name"] == l["tile"]["neighbors"][1]);
        assert!(east.is_none_or(|m| m["tile"]["neighbors"][3] == l["name"]));
    }
    assert!(list.iter().any(|l| list.iter().any(|m| m["name"] == l["tile"]["neighbors"][1])));
    assert!(run(&w, json!({ "do": "show", "set": set(list), "index": 0, "dpi": 40 })).is_ok());
}

/// T11.09: yol boyunca plan ve altında boy kesit.
#[test]
fn along_the_road() {
    let w = Work::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/yol/baglanti.dxf")).unwrap().0;
    let ask = json!({ "do": "along", "scale": 1000, "setup": { "paper": "A3" }, "name": "Km {0} – {1}", "words": words() });
    assert_eq!(run(&w, ask.clone()), Err("plot_road"));
    let ground = &serde_json::to_value(w.terrain().choices()).unwrap()[0]["source"];
    let pi = |x: f64, y: f64| json!({ "x": 465_000.0 + x, "y": 4_204_000.0 + y, "r": 350.0, "ls": 90.0 });
    let road = json!({ "pis": [pi(0.0, 0.0), pi(620.0, 330.0), pi(1250.0, 60.0)],
        "pvis": [{ "s": 0.0, "z": 943.0 }, { "s": 1364.0, "z": 955.9 }], "speed": 80.0, "emax": 8.0, "lanes": 3.5, "shoulder": 1.0,
        "crossfall": 2.5, "ditchDepth": 0.0, "widening": false, "interval": 20.0 });
    let s = w.terrain().update(&serde_json::from_value(json!({ "ground": ground, "road": road })).unwrap());
    let long = serde_json::to_value(s).unwrap()["road"]["length"].as_f64().unwrap();
    let v = run(&w, ask).unwrap();
    let list = v.as_array().unwrap();
    let mut at = 0.0;
    for l in list {
        let view = &l["ports"][1]["view"];
        assert_eq!(view["from"].as_f64().unwrap(), at);
        at = view["to"].as_f64().unwrap();
    }
    assert!((at - long).abs() < 1e-6 && list.len() >= 4 && list[0]["name"].as_str().unwrap().starts_with("Km 0+000"));
    let png = run(&w, json!({ "do": "show", "set": set(list), "index": 1, "dpi": 60 })).unwrap();
    assert_eq!(png["size"], json!([420.0, 297.0]));
}

/// T11.13: görüntü biçimleri; çözünürlük dosyada yazar.
#[test]
fn picture_formats() {
    let dir = Dir::new("bicim");
    let w = Work::blank().0;
    line(&w, O, [O[0] + 50.0, O[1]], "0");
    let l = sheet("a/b", json!([plan(frame(30.0, 40.0, 230.0, 150.0), O, 1000.0)]));
    for (dpi, size) in [(150.0, [1754, 1240]), (300.0, [3508, 2480])] {
        for (f, name) in [("png", "p.png"), ("tiff", "p.tif")] {
            write(&w, set(std::slice::from_ref(&l)), &[0], f, &dir.at(name), dpi);
            let (x, y) = image::open(dir.at(name)).unwrap().dimensions();
            assert!(x.abs_diff(size[0]) <= 1 && y.abs_diff(size[1]) <= 1, "{x} {y}");
        }
        let png = std::fs::read(dir.at("p.png")).unwrap();
        let at = png.windows(4).position(|w| w == b"pHYs").unwrap() + 4;
        let per = u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        assert!((f64::from(per) * 0.0254 - dpi).abs() < 0.05);
    }
    // iki pafta iki dosyadır; numaralar aynıysa ikincisi ayrılır
    let mut twin = l.clone();
    twin["number"] = json!("1");
    let s = write(&w, set(&[l, twin]), &[0, 1], "svg", &dir.at("s.svg"), 0.0);
    assert_eq!(s["files"], json!([dir.at("s_1.svg"), dir.at("s_1(2).svg")]));
    let svg = std::fs::read_to_string(dir.at("s_1.svg")).unwrap();
    assert!(svg.starts_with("<svg") && svg.contains("width=\"297mm\"") && svg.contains("height=\"210mm\""), "{}", &svg[..300]);
    let bad =
        json!({ "do": "write", "set": set(&[sheet("a", json!([]))]), "which": [0], "format": "png", "path": dir.at("x.png"), "dpi": 5 });
    assert_eq!(run(&w, bad), Err("invalid"));
}

/// T11.10: başka projeden sayfa ayarı ve pafta.
#[test]
fn setups_come_from_another_project() {
    let dir = Dir::new("ayar");
    let w = Work::blank().0;
    let modules = json!({ "setups": [{ "name": "A1 siyah", "paper": "A1", "tone": "black" }], "sheets": [sheet("Kapak", json!([]))] });
    let state = json!({ "crs": 5254, "visible": [], "terrainOpen": false, "terrain": null, "modules": modules });
    let file = pegax_project::save(&dir.at("a.pegax"), &w.origin(), serde_json::from_value(state).unwrap()).unwrap();
    let v = run(&w, json!({ "do": "take", "path": file })).unwrap();
    assert_eq!(
        (&v["setups"][0]["name"], &v["setups"][0]["paper"], &v["sheets"][0]["name"]),
        (&json!("A1 siyah"), &json!("A1"), &json!("Kapak"))
    );
    assert_eq!(run(&w, json!({ "do": "take", "path": dir.at("yok.pegax") })), Err("project_corrupt"));
}
