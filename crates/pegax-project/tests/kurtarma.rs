//! Kurtarma kopyası: kilit, sahiplenme, silme, proje dosyasıyla ilişkisi.

use pegax_project::recovery::Recovery;
use pegax_project::*;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn folder(name: &str) -> Folder {
    let p = std::env::temp_dir().join(format!("pegax-kurtarma-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&p).unwrap();
    Folder(p)
}
fn origin(path: &Path) -> Origin {
    Origin {
        path: path.into(),
        stamp: Stamp::of(b"a"),
        layers: vec![("0".into(), true), ("YOL".into(), true)],
        changes: Default::default(),
    }
}
fn state(z: f64) -> State {
    let ground = json!({ "kind": "triangles", "layer": 1 });
    let settings =
        json!({ "ground": ground, "edits": [{ "source": ground, "tool": "setZ", "x": 465436.8261234567, "y": 5e-324, "z": z }] });
    State {
        crs: 2320,
        visible: vec![false, true],
        terrain_open: true,
        terrain: Some(serde_json::from_value(settings).unwrap()),
        modules: Default::default(),
    }
}
fn files(dir: &Path) -> usize {
    std::fs::read_dir(dir).map_or(0, |d| d.count())
}

/// Çöken pencerenin (kilidi kalkmış) çalışması bit bit geri gelir; yaşayan pencereninki önerilmez.
#[test]
fn a_crashed_window_is_recovered_and_a_living_one_is_left_alone() {
    let dir = folder("cokme");
    let slots = dir.0.join("kurtarma");
    let drawing = dir.0.join("a.ncz");
    std::fs::write(&drawing, b"a").unwrap();
    let o = origin(&drawing);
    let mut first = Recovery::new(slots.clone());
    assert!(first.list().is_empty() && !slots.exists());
    first.write(&o, None, state(1.0)).unwrap();
    first.write(&o, None, state(0.1 + 0.2)).unwrap();
    assert_eq!(files(&slots), 2, "aynı yuvaya yazılır");

    let mut second = Recovery::new(slots.clone());
    let id = first.list()[0].id.clone();
    assert!(first.list()[0].own);
    assert!(second.list().is_empty());
    assert!(second.open(&id).is_err() && second.discard(&id).is_err());
    assert_eq!(first.list().len(), 1);

    drop(first); // çökme
    let found = second.list();
    assert!(!found[0].own);
    assert_eq!((found.len(), &found[0].id, &found[0].file, found[0].newer), (1, &id, &None, false));
    assert_eq!(found[0].drawing, drawing.to_string_lossy());
    let r = second.open(&id).unwrap();
    assert_eq!((r.drawing, r.project.crs, r.project.terrain_open), (Some(drawing), 2320, true));
    let back = r.project.restore(&o);
    assert_eq!((back.visible, back.terrain), (vec![false, true], state(0.1 + 0.2).terrain));

    // yuva artık ikincinin: üçüncü göremez, kaydedince iz kalmaz
    let mut third = Recovery::new(slots.clone());
    assert!(third.list().is_empty() && third.open(&id).is_err());
    second.write(&o, None, state(3.0)).unwrap();
    assert_eq!(files(&slots), 2);
    second.clear().unwrap();
    second.clear().unwrap();
    assert_eq!(files(&slots), 0);
    assert!(third.list().is_empty());
}

/// Kurtarma yarıda kalırsa kopya durur; istenmezse yalnız o silinir.
#[test]
fn a_copy_stays_until_it_is_saved_or_refused() {
    let dir = folder("kalir");
    // Windows'ta sürücü harfi alır
    let gone = std::path::absolute("/yok/a.ncz").unwrap();
    let o = origin(&gone);
    for z in [1.0, 2.0] {
        Recovery::new(dir.0.clone()).write(&o, None, state(z)).unwrap();
        std::thread::sleep(Duration::from_millis(3));
    }
    let mut r = Recovery::new(dir.0.clone());
    let found = r.list();
    assert!(found.len() == 2 && found[0].saved > found[1].saved);
    let opened = r.open(&found[0].id).unwrap();
    assert_eq!((opened.drawing, Path::new(&opened.wanted)), (None, &*gone));
    r.release();
    assert_eq!(Recovery::new(dir.0.clone()).list(), found);
    r.discard(&found[0].id).unwrap();
    assert_eq!(r.list(), found[1..]);
    // kendi kopyası da silinebilir; sonraki yazış yeni yuva açar
    r.write(&o, None, state(3.0)).unwrap();
    let own = r.list()[0].id.clone();
    r.discard(&own).unwrap();
    assert_eq!(r.list(), found[1..]);
    // bozuk kopya öbürlerini gizlemez; klasörün dışı gösterilemez
    std::fs::write(dir.0.join("1-1.pegax"), "{").unwrap();
    assert_eq!(r.list(), found[1..]);
    assert!(matches!(r.open("1-1"), Err(Error::Corrupt(_))));
    std::fs::write(dir.0.with_extension("pegax"), "x").unwrap();
    let outside = format!("../{}", dir.0.file_name().unwrap().to_str().unwrap());
    assert!(r.discard(&outside).is_err() && r.discard("").is_err() && dir.0.with_extension("pegax").exists());
    std::fs::remove_file(dir.0.with_extension("pegax")).unwrap();
}

/// Proje dosyasına dokunulmaz; çizim bulunur; projenin sonradan yazıldığı söylenir.
#[test]
fn the_project_file_is_never_touched() {
    let dir = folder("proje");
    let (slots, drawing) = (dir.0.join("kurtarma"), dir.0.join("a.ncz"));
    std::fs::write(&drawing, b"a").unwrap();
    let o = origin(&drawing);
    let file = save(&dir.0.join("iş.pegax"), &o, state(1.0)).unwrap();
    let before = std::fs::read(&file).unwrap();
    let mut a = Recovery::new(slots.clone());
    let age = |t| std::fs::File::options().write(true).open(&file).unwrap().set_modified(t).unwrap();
    age(SystemTime::now() - Duration::from_secs(60));
    a.write(&o, Some(file.clone()), state(2.0)).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), before);
    // çizimin yolu kopyaya göre değil, projeye göre yazılır
    let copy = std::fs::read(slots.join(format!("{}.pegax", a.list()[0].id))).unwrap();
    assert_eq!(serde_json::from_slice::<serde_json::Value>(&copy).unwrap()["drawing"]["relative"], "a.ncz");
    drop(a);

    let mut b = Recovery::new(slots);
    let found = b.list().remove(0);
    assert_eq!((found.file.as_ref(), found.newer), (Some(&file), false));
    age(SystemTime::now() + Duration::from_secs(60));
    assert!(b.list()[0].newer);
    let r = b.open(&found.id).unwrap();
    assert_eq!((r.file, r.newer, r.drawing), (Some(file), true, Some(drawing)));
}
