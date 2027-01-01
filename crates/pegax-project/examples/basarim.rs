//! Şartnamenin performans hedefleri (Bölüm 12) ve kötüleşme sayacının işleri; ikisini de `./basarim.sh` koşar.
//!
//! - `basarim cizim <dosya.dwg> <nesne sayısı>`: ölçülecek çizimi yazar.
//! - `basarim olc <dosya.dwg>`: açma, bellek, kaydetme ve geri almayı ölçer; hedefi aşan varsa çıkış kodu 1'dir.
//! - `basarim say <iş> <klasör> [hazirlik]`: valgrind altında komut sayısı ölçülecek iş; `hazirlik` işin kendisini atlar.

use pegax_edit::{blank, Editor, Request};
use pegax_model::{Document, Entity, Kind};
use pegax_project::{State, Work};
use pegax_tin::delaunay::Delaunay;
use serde_json::{json, Value};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Izgarada parseller, içlerinde adları, noktalar ve kenarlarda çizgiler.
fn city(n: usize) -> Document {
    let mut d = blank();
    for l in ["PARSEL", "PARSEL_NO", "NOKTA", "YOL_KENAR"] {
        d.add_layer(l, 0xFFFF_FFFF);
    }
    let side = (n as f64 / 4.0).sqrt().ceil() as usize;
    for k in 0..n {
        let (i, j) = ((k / 4) % side, (k / 4) / side);
        let (x, y) = (465_000.0 + 50.0 * i as f64, 4_204_000.0 + 50.0 * j as f64);
        let mut e = match k % 4 {
            0 => Entity::new(Kind::Line, vec![x, y, 0.0, x + 20.0 + (k % 97) as f64, y, 0.0], vec![]),
            1 => Entity::new(Kind::Text, vec![x + 20.0, y + 20.0, 0.0, 2.0, 0.0, 1.0, 0.0, x, y], vec![0, 0, 0, -1, 0]),
            2 => Entity::new(Kind::Point, vec![x + 10.0, y + 10.0, 900.0 + (k % 501) as f64 / 10.0], vec![]),
            _ => Entity::new(Kind::LwPolyline, vec![0.0, x, y, 0.0, x + 40.0, y, 0.0, x + 40.0, y + 40.0, 0.0, x, y + 40.0, 0.0], vec![1]),
        };
        e.layer = Some(["YOL_KENAR", "PARSEL_NO", "NOKTA", "PARSEL"][k % 4].into());
        e.s = match k % 4 {
            1 => vec![Some(format!("{i}/{j}"))],
            2 => vec![Some(k.to_string()), Some("AĞAÇ".into())],
            _ => vec![],
        };
        d.push(&e);
    }
    d
}

/// Sürecin şimdiki ve en yüksek belleği, bayt (yalnız Linux).
fn memory() -> [f64; 2] {
    let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    ["VmRSS:", "VmHWM:"].map(|k| {
        let l = s.lines().find_map(|l| l.strip_prefix(k)).unwrap_or_default();
        l.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()).unwrap_or(f64::NAN) * 1024.0
    })
}
fn edit(w: &Work, r: Value) -> Value {
    let r = serde_json::from_value::<Request>(r).expect("istek");
    w.edit(r).unwrap_or_else(|e| panic!("{e:?}"))
}
fn line(k: usize) -> Value {
    let (x, y) = (465_000.0 + 7.0 * k as f64, 4_204_000.0);
    json!({"cmd": "add", "shapes": [{"kind": "path", "points": [[x, y, 0, 0], [x + 5.0, y + 5.0, 0, 0]]}]})
}

fn measure(path: &Path) -> bool {
    let mut ok = true;
    let mut row = |name: &str, value: f64, unit: &str, most: f64| {
        let good = value <= most;
        ok &= good;
        println!("| {name} | {value:.2} {unit} | {most} {unit} | {} |", if good { "✓" } else { "✗" });
    };
    let seconds = |t: Instant| t.elapsed().as_secs_f64();
    println!("| Ölçü | Sonuç | Hedef | |\n|---|---|---|---|");
    let megabytes = std::fs::metadata(path).expect("çizim").len() as f64 / 1e6;
    let t = Instant::now();
    let first = pegax_project::glimpse(path);
    row(&format!("İlk görüntü ({:.1} MB)", first.len() as f64 / 1e6), if first.is_empty() { f64::NAN } else { seconds(t) }, "s", 1.0);
    drop(first);
    let t = Instant::now();
    let (work, view) = Work::open(path.to_owned()).expect("çizim açılmadı");
    let took = seconds(t);
    let n = work.editor().doc().entities.len();
    row(&format!("{megabytes:.0} MB DWG açma ({n} nesne, ekran verisi {:.0} MB)", view.len() as f64 / 1e6), took, "s", 5.0);
    drop(view);
    row("Bellek, açık çizim", memory()[0] / 1e9, "GB", 1.0);
    row("Bellek, açılırken en yüksek", memory()[1] / 1e9, "GB", 1.0);

    // düzenleme ve geri alma: ekranın verisi de içindedir
    let (mut undo, mut redo) = (Duration::ZERO, Duration::ZERO);
    edit(&work, line(0));
    (1..40).for_each(|k| drop(edit(&work, line(k))));
    let ids: Vec<usize> = (0..3000).collect();
    edit(&work, json!({"cmd": "move", "ids": ids, "d": [3.0, 1.0], "copy": false}));
    edit(&work, json!({"cmd": "delete", "ids": (3000..6000).collect::<Vec<_>>()}));
    for (cmd, most) in [("undo", &mut undo), ("redo", &mut redo)] {
        for _ in 0..42 {
            let t = Instant::now();
            edit(&work, json!({"cmd": cmd}));
            black_box(work.view(false));
            *most = t.elapsed().max(*most);
        }
    }
    row("Geri alma, en yavaş adım (42 adım; ikisi 3000 nesneli)", undo.as_secs_f64() * 1e3, "ms", 100.0);
    row("Yineleme, en yavaş adım", redo.as_secs_f64() * 1e3, "ms", 100.0);

    let to = path.with_file_name("kayit.dwg");
    let t = Instant::now();
    work.save(&to).expect("kaydedilmedi");
    row("DWG kaydetme", seconds(t), "s", 3.0);
    let _ = std::fs::remove_file(to);
    let to = path.with_file_name("kayit.pegax");
    let t = Instant::now();
    work.save_project(&to, state()).expect("proje kaydedilmedi");
    row("Proje kaydetme, çizimi içinde", seconds(t), "s", 3.0);
    let _ = std::fs::remove_file(to);
    ok
}
fn state() -> State {
    serde_json::from_value(json!({"crs": 5254, "visible": [], "terrain": null, "terrainOpen": false})).expect("durum")
}

/// Açılınca çizimin özgün hali arka planda sıkıştırılır; ölçülen işe karışmasın diye önce o biter.
fn opened(dwg: &Path, folder: &Path) -> Work {
    let (w, _) = Work::open(dwg.to_owned()).unwrap();
    w.save_project(&folder.join("say.pegax"), state()).expect("proje kaydedilmedi");
    w
}

/// Sayacın bir işi: hazırlık, sonra ölçülen kısım. İkisinin farkı işin maliyetidir.
fn count(what: &str, folder: &Path, only_setup: bool) {
    const N: usize = 40_000;
    let work = |f: &dyn Fn()| {
        if !only_setup {
            f()
        }
    };
    let dwg = folder.join("say.dwg");
    match what {
        "dwg_oku" => work(&|| drop(black_box(pegax_io::read_file(&dwg).unwrap()))),
        "ac" => {
            let d = std::cell::Cell::new(Some(city(N)));
            work(&|| drop(black_box(pegax_model::wire::encode(&Editor::new(d.take().unwrap()).1))));
        }
        "dwg_yaz" => {
            let d = city(N);
            work(&|| {
                black_box(pegax_io::save(&folder.join("yaz.dwg"), &d).unwrap());
            });
        }
        "proje_yaz" => {
            // açılıştaki sıkıştırma da içindedir
            work(&|| drop(black_box(opened(&dwg, folder))));
        }
        "geri_al" => {
            let w = opened(&dwg, folder);
            edit(&w, line(0));
            work(&|| {
                for k in 1..200 {
                    edit(&w, line(k));
                    black_box(w.view(false));
                }
                for _ in 0..200 {
                    edit(&w, json!({"cmd": "undo"}));
                    black_box(w.view(false));
                }
            });
        }
        "sec" => {
            let w = opened(&dwg, folder);
            edit(&w, line(0));
            work(&|| {
                for k in 0..50 {
                    let (x, y) = (465_000.0 + 40.0 * k as f64, 4_204_000.0 + 30.0 * k as f64);
                    edit(&w, json!({"cmd": "window", "a": [x, y], "b": [x + 900.0, y + 900.0], "crossing": true, "visible": []}));
                    edit(&w, json!({"cmd": "snap", "x": x, "y": y, "max": 15.0, "from": null, "visible": []}));
                }
            });
        }
        "yuzey" => {
            // yarı düzenli 150×150 nokta
            let (x, y): (Vec<f64>, Vec<f64>) = (0..22_500)
                .map(|k| {
                    let (i, j) = ((k % 150) as f64, (k / 150) as f64);
                    let shift = |a: usize| ((k * a) % 101) as f64 / 25.0;
                    (500_000.0 + 10.0 * i + shift(37), 4_400_000.0 + 10.0 * j + shift(61))
                })
                .unzip();
            work(&|| drop(black_box(Delaunay::new(&x, &y))));
        }
        _ => panic!("bilinmeyen iş: {what}"),
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    match a[..] {
        ["cizim", path, n] => {
            pegax_io::save(path.as_ref(), &city(n.parse().expect("nesne sayısı"))).expect("yazılmadı");
        }
        ["olc", path] => std::process::exit(!measure(&PathBuf::from(path)) as i32),
        ["say", what, folder] => count(what, folder.as_ref(), false),
        ["say", what, folder, "hazirlik"] => count(what, folder.as_ref(), true),
        _ => panic!("kullanım: basarim cizim|olc|say …"),
    }
}
