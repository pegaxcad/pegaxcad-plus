//! Çizimi içinde taşıyan proje dosyası: kayıpsız gidiş–dönüş, eski biçim, yarıda kesilen kayıt, bozuk dosya, tanınmayan bölüm.

use pegax_edit::Request;
use pegax_model::{codec, Entity, Kind};
use pegax_project::container::{self, Section};
use pegax_project::{Error, State, Work};
use std::path::{Path, PathBuf};

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn folder(name: &str) -> Folder {
    let p = std::env::temp_dir().join(format!("pegax-kap-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).unwrap();
    Folder(p)
}
fn testdata() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata")
}
fn state(w: &Work) -> State {
    let visible = w.editor().doc().layers.iter().map(|l| l.visible).collect();
    State { crs: 5254, visible, terrain_open: false, terrain: None, modules: Default::default() }
}
/// Açılış, arayüzün yaptığı sırayla.
fn reopen(path: &Path) -> Work {
    let o = pegax_project::open(path).unwrap();
    assert_eq!(o.drawing.as_deref(), Some(path));
    let w = Work::open(o.drawing.unwrap()).unwrap().0;
    // proje arayüzden geçip gelir
    let project = serde_json::from_str(&serde_json::to_string(&o.project).unwrap()).unwrap();
    let r = w.restore(&project);
    assert!(!r.changed && r.skipped == 0 && r.missing.is_empty(), "{r:?}");
    w
}
fn bytes(w: &Work) -> Vec<u8> {
    codec::encode(w.editor().doc())
}
fn line(layer: &str, k: f64) -> Entity {
    Entity { layer: Some(layer.into()), ..Entity::new(Kind::Line, vec![k, 0.1 + 0.2, 5.0, k + 1.0 / 3.0, 7.0, 9.0], vec![]) }
}

#[test]
fn every_sample_drawing_comes_back_bit_by_bit() {
    let f = folder("ornek");
    let mut files = vec![];
    let mut folders = vec![testdata()];
    while let Some(d) = folders.pop() {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                folders.push(p);
            } else if p.extension().is_some_and(|x| ["dxf", "dwg", "ncz", "xml", "kml", "kmz"].iter().any(|k| x.eq_ignore_ascii_case(k))) {
                files.push(p);
            }
        }
    }
    let mut seen = 0;
    std::thread::scope(|s| {
        let tasks: Vec<_> = (0..4)
            .map(|k| {
                let (files, f) = (&files, &f);
                s.spawn(move || {
                    let mut seen = 0;
                    for (i, file) in files.iter().enumerate().skip(k).step_by(4) {
                        let Ok((w, _)) = Work::open(file.clone()) else { continue };
                        // düzenleme: biri silinir, yeni katmanda iki çizgi eklenir
                        let first = {
                            let e = w.editor();
                            let d = e.doc();
                            let at = d.entities.iter().position(|x| !x.is_deleted() && !d.layers.iter().any(|l| l.locked));
                            at.map(|i| i as u32)
                        };
                        let new = [line("KENDİ", 1.0), line("KENDİ 2", 1e6)];
                        // kendisi kilitli nesne silinemez
                        let done = w.editor().commit(first.into_iter().collect(), &new).is_ok();
                        assert!(done || w.editor().commit(vec![], &new).is_ok(), "{}", file.display());
                        let target = f.0.join(format!("{i}.pegax"));
                        let written = w.save_project(&target, state(&w)).unwrap();
                        assert_eq!(written, target);
                        let back = reopen(&target);
                        assert_eq!(back.origin().changes, w.origin().changes, "{}", file.display());
                        assert!(bytes(&back) == bytes(&w), "{}", file.display());
                        // yeniden kaydedilince de aynı dosya
                        let again = f.0.join(format!("{i}-2.pegax"));
                        back.save_project(&again, state(&back)).unwrap();
                        assert!(bytes(&reopen(&again)) == bytes(&w), "{}", file.display());
                        seen += 1;
                    }
                    seen
                })
            })
            .collect();
        seen = tasks.into_iter().map(|t| t.join().unwrap()).sum();
    });
    assert_eq!(seen, files.len(), "açılamayan örnek var");
}

#[test]
fn a_million_objects_come_back() {
    let f = folder("milyon");
    let (w, _) = Work::blank();
    let list: Vec<Entity> = (0..1_000_000).map(|k| line(["YOL", "SU", "0"][k % 3], k as f64 / 7.0)).collect();
    w.editor().commit(vec![], &list).unwrap();
    // yarısı çizimin kendisi, yarısı değişiklik olsun
    let first = f.0.join("a.pegax");
    w.save_project(&first, state(&w)).unwrap();
    let back = reopen(&first);
    assert_eq!(back.editor().doc().entities.len(), 1_000_000);
    assert!(bytes(&back) == bytes(&w));
}

#[test]
fn the_old_file_opens_and_is_kept_beside() {
    let f = folder("eski");
    let drawing = f.0.join("a.NCZ");
    std::fs::copy(testdata().join("Ucgen_Model.NCZ"), &drawing).unwrap();
    let (w, _) = Work::open(drawing.clone()).unwrap();
    w.editor().commit(vec![0], &[line("YENİ", 3.0)]).unwrap();
    let file = f.0.join("iş.pegax");
    pegax_project::save(&file, &w.origin(), state(&w)).unwrap();
    let old = std::fs::read(&file).unwrap();
    // eski dosya: çizimi dışarıda
    let o = pegax_project::open(&file).unwrap();
    assert_eq!(o.drawing.as_ref(), Some(&drawing));
    let w2 = Work::open(o.drawing.unwrap()).unwrap().0;
    w2.restore(&o.project);
    w2.save_project(&file, state(&w2)).unwrap();
    assert_eq!(std::fs::read(f.0.join("iş.pegax.yedek")).unwrap(), old);
    assert!(container::is_container(&std::fs::read(&file).unwrap()));
    // dış çizim silinince de açılır; yeni biçimin üstüne yazınca yedek çoğalmaz
    std::fs::remove_file(&drawing).unwrap();
    let w3 = reopen(&file);
    assert!(bytes(&w3) == bytes(&w));
    w3.save_project(&file, state(&w3)).unwrap();
    assert_eq!(std::fs::read_dir(&f.0).unwrap().count(), 2);
    // çizimi bulunamayan eski proje bugünkü gibi yerini sorar
    std::fs::write(f.0.join("eski.pegax"), old).unwrap();
    assert!(pegax_project::open(&f.0.join("eski.pegax")).unwrap().drawing.is_none());
}

#[test]
fn recovery_after_a_save_reads_the_drawing_from_the_project() {
    let f = folder("kurtar");
    let drawing = f.0.join("a.NCZ");
    std::fs::copy(testdata().join("Ucgen_Model.NCZ"), &drawing).unwrap();
    let (w, _) = Work::open(drawing.clone()).unwrap();
    let file = f.0.join("iş.pegax");
    w.save_project(&file, state(&w)).unwrap();
    std::fs::remove_file(&drawing).unwrap();
    w.editor().commit(vec![1], &[line("SONRA", 8.0)]).unwrap();
    let mut r = pegax_project::recovery::Recovery::new(f.0.join("kurtarma"));
    r.write(&w.origin(), Some(file.clone()), state(&w)).unwrap();
    let id = r.list()[0].id.clone();
    let c = r.open(&id).unwrap();
    assert_eq!(c.drawing.as_ref(), Some(&file));
    let back = Work::open(c.drawing.unwrap()).unwrap().0;
    let restored = back.restore(&c.project);
    assert!(!restored.changed && restored.skipped == 0);
    assert!(bytes(&back) == bytes(&w));
}

#[test]
fn unknown_sections_survive_and_damage_is_told() {
    let f = folder("bolum");
    let (w, _) = Work::blank();
    w.editor().commit(vec![], &[line("A", 1.0)]).unwrap();
    let file = f.0.join("a.pegax");
    w.save_project(&file, state(&w)).unwrap();
    let mut list = container::read(&std::fs::read(&file).unwrap()).unwrap();
    let future = Section::new("GELECEK", &[7; 5000]);
    list.push(future.clone());
    let mut out = vec![];
    container::write(&list, &mut out).unwrap();
    std::fs::write(&file, &out).unwrap();
    let back = reopen(&file);
    back.save_project(&file, state(&back)).unwrap();
    assert!(container::read(&std::fs::read(&file).unwrap()).unwrap().contains(&future));
    // ortası bozuk dosya: hata, çökme değil
    let k = out.len() / 2;
    out[k] ^= 1;
    std::fs::write(&file, &out).unwrap();
    assert!(matches!(pegax_project::open(&file), Err(Error::Corrupt(_))));
    assert!(matches!(Work::open(file), Err(Error::Corrupt(_))));
}

/// Kaydederken öldürülen süreç: dosya hep açılır. Çocuk süreç bu sınamanın kendisidir (`KAP_YAZ`).
#[test]
fn a_killed_save_leaves_a_readable_file() {
    if let Ok(file) = std::env::var("KAP_YAZ") {
        let (w, _) = Work::blank();
        w.editor().commit(vec![], &(0..20_000).map(|k| line("A", k as f64)).collect::<Vec<_>>()).unwrap();
        loop {
            w.save_project(file.as_ref(), state(&w)).unwrap();
        }
    }
    let f = folder("oldur");
    let file = f.0.join("a.pegax");
    let start = || {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "a_killed_save_leaves_a_readable_file", "--nocapture"])
            .env("KAP_YAZ", &file)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap()
    };
    for k in 0..6 {
        let mut child = start();
        let begin = std::time::Instant::now();
        while !file.exists() && begin.elapsed().as_secs() < 60 {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        std::thread::sleep(std::time::Duration::from_millis(37 * k + 11));
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(reopen(&file).editor().doc().entities.len(), 20_000);
    }
}

/// Seçme, geri alma gibi işler dosyadan açılan çizimde de sürer.
#[test]
fn work_goes_on_after_opening() {
    let f = folder("surer");
    let (w, _) = Work::blank();
    w.editor().commit(vec![], &[line("A", 1.0), line("B", 2.0)]).unwrap();
    let file = f.0.join("a");
    let file = w.save_project(&file, state(&w)).unwrap();
    assert_eq!(file.extension().unwrap(), "pegax");
    let back = reopen(&file);
    back.editor().commit(vec![0], &[line("C", 3.0)]).unwrap();
    back.save_project(&file, state(&back)).unwrap();
    let last = reopen(&file);
    assert!(bytes(&last).len() < bytes(&back).len() + 1000);
    assert_eq!(last.editor().doc().entities.iter().filter(|e| !e.is_deleted()).count(), 2);
    let undo: Request = serde_json::from_value(serde_json::json!({ "cmd": "undo" })).unwrap();
    assert!(back.edit(undo).is_ok());
    assert_eq!(back.editor().doc().entities.iter().filter(|e| !e.is_deleted()).count(), 2);
}
