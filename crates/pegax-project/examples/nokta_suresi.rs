//! Büyük nokta listesinin süresi (T13.06): `cargo run --release -p pegax-project --example nokta_suresi [satır]`.
use pegax_project::{Task, Work};
use serde_json::json;
use std::fmt::Write;
use std::time::Instant;

fn main() {
    let n: usize = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(1_000_000);
    let mut text = String::new();
    for k in 0..n {
        let (i, j) = ((k % 1000) as f64, (k / 1000) as f64);
        let _ = writeln!(
            text,
            "{},{:.3},{:.3},{:.3},ZEMIN",
            k + 1,
            450_000.0 + 5.0 * i,
            4_400_000.0 + 5.0 * j,
            1000.0 + (i * 0.01).sin() * 5.0
        );
    }
    let path = std::env::temp_dir().join(format!("pegax-nokta-{}.csv", std::process::id()));
    std::fs::write(&path, &text).expect("geçici dosya");
    println!("{n} satır, {:.1} MB", text.len() as f64 / 1e6);
    drop(text);
    let w = Work::blank().0;
    let jobs = [
        ("önizleme", json!({ "do": "read", "path": path })),
        ("denetim", json!({ "do": "check", "path": path, "crs": 5254, "geoid": false })),
        ("alma", json!({ "do": "import", "path": path, "crs": 5254, "geoid": false, "average": false, "layer": "N", "clash": "replace" })),
    ];
    for (name, job) in jobs {
        let t = Instant::now();
        let task: Task = serde_json::from_value(json!({ "module": "survey", "job": job })).expect("geçerli görev");
        w.run(task).expect("alınır");
        println!("{name}: {:.2} s", t.elapsed().as_secs_f64());
    }
    let _ = std::fs::remove_file(&path);
}
