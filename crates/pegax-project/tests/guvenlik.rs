//! Veri güvenliği (şartname Bölüm 12): süreç öldürme, zamanlanmış yedek, sınırsız geri alma.

use pegax_edit::Request;
use pegax_project::recovery::Recovery;
use pegax_project::{State, Work};
use serde_json::json;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pegax-guvenlik-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
fn state() -> State {
    State { crs: 5254, visible: vec![true], terrain_open: false, terrain: None, modules: Default::default() }
}
/// `k`. işlem: ucu k'da biten çizgi.
fn draw(w: &Work, k: u32) {
    let line = json!({"kind": "path", "points": [[0, 0, 0, 0], [k, 1, 0, 0]]});
    w.edit(serde_json::from_value::<Request>(json!({"cmd": "add", "shapes": [line], "layer": "0"})).unwrap()).unwrap();
}

/// Çocuk süreç: durmadan çizer, her işlemden sonra kopyayı yazıp sıra numarasını bildirir.
#[test]
#[ignore = "yalnız `a_killed_process_loses_only_the_last_step` çağırır"]
fn worker() {
    let Some(dir) = std::env::var_os("PEGAX_COCUK") else { return };
    let w = Work::blank().0;
    let mut r = Recovery::new(dir.into());
    for k in 1..=u32::MAX {
        draw(&w, k);
        r.write(&w.origin(), None, state()).unwrap();
        println!("yazıldı {k}");
    }
}

/// Süreç her seferinde başka bir anda, yazmanın ortasında öldürülür: kopya hep okunur ve bildirilen son işlemi içerir.
#[test]
fn a_killed_process_loses_only_the_last_step() {
    for round in 0..12u64 {
        let dir = temp(&format!("oldur-{round}"));
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["worker", "--exact", "--ignored", "--nocapture"])
            .env("PEGAX_COCUK", &dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let out = child.stdout.take().unwrap();
        let (first, started) = std::sync::mpsc::channel();
        let reader = std::thread::spawn(move || {
            let told =
                BufReader::new(out).lines().map_while(Result::ok).filter_map(|l| l.split("yazıldı ").nth(1)?.trim().parse::<u32>().ok());
            told.inspect(|_| drop(first.send(()))).last().unwrap_or(0)
        });
        // yavaş makinede sürecin açılması uzun sürer: süre ilk kopyadan sonra sayılır
        started.recv_timeout(Duration::from_secs(30)).expect("çocuk hiç yazamadı");
        std::thread::sleep(Duration::from_millis(23 * round));
        child.kill().unwrap(); // Unix'te SIGKILL
        child.wait().unwrap();
        let told = reader.join().unwrap();
        assert!(told > 0, "çocuk hiç yazamadı");

        let mut r = Recovery::new(dir.clone());
        let found = r.list();
        assert_eq!(found.len(), 1, "yarım dosya kopya sayılmaz");
        let back = r.open(&found[0].id).unwrap();
        let w = Work::blank().0;
        w.restore(&back.project);
        let e = w.editor();
        let n = e.doc().entities.iter().filter(|x| !x.is_deleted()).count() as u32;
        assert!(n == told || n == told + 1, "{told} işlem bildirildi, {n} nesne geri geldi");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Yedekler zamanla birikmez, başka projeninkine karışmaz, kullanıcının dosyasına yazılmaz; her biri geri açılır.
#[test]
fn backups_rotate_and_open() {
    let dir = temp("yedek");
    let r = Recovery::new(dir.join("kurtarma"));
    let file = dir.join("proje.pegax");
    std::fs::write(&file, b"kullanicinin").unwrap();
    let w = Work::blank().0;
    for k in 1..=5 {
        draw(&w, k);
        r.backup(&w.origin(), Some(file.clone()), state(), 3).unwrap();
    }
    let other = Work::blank().0;
    r.backup(&other.origin(), Some(dir.join("baska.pegax")), state(), 3).unwrap();
    assert_eq!(std::fs::read(&file).unwrap(), b"kullanicinin");
    let all = r.backup_list();
    let own: Vec<_> = all.iter().filter(|b| b.file.as_deref() == Some(Path::new(&file))).collect();
    assert_eq!((all.len(), own.len()), (4, 3));
    let counts: Vec<usize> = own
        .iter()
        .map(|b| {
            let w = Work::blank().0;
            w.restore(&r.backup_open(&b.id).unwrap().project);
            let e = w.editor();
            let n = e.doc().entities.iter().filter(|x| !x.is_deleted()).count();
            n
        })
        .collect();
    assert_eq!(counts, [5, 4, 3], "yeniden eskiye");
    assert!(r.list().is_empty(), "yedek, çökme kopyası gibi önerilmez");
    for bad in ["../proje", "x", "", "00-../a"] {
        assert!(r.backup_open(bad).is_err(), "{bad}");
    }
}

/// Geri almanın sınırı yoktur ve kaydetmek geçmişi silmez.
#[test]
fn undo_has_no_limit_and_survives_saving() {
    let dir = temp("geri");
    let w = Work::blank().0;
    for k in 1..=5000 {
        draw(&w, k);
        if k == 2500 {
            pegax_project::save(&dir.join("a.pegax"), &w.origin(), state()).unwrap();
            w.save(&dir.join("a.dwg")).unwrap();
        }
    }
    let mut e = w.editor();
    assert_eq!(e.history().1, 5000);
    let mut n = 0;
    while e.undo() {
        n += 1;
    }
    assert_eq!((n, e.doc().entities.iter().filter(|x| !x.is_deleted()).count()), (5000, 0));
    while e.redo() {}
    assert_eq!(e.history().1, 5000);
}
