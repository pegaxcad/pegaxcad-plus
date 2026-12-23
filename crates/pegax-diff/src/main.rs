//! `pegax-diff <hakem klasörü> <testdata klasörü>`: hakemin ürettiği her `<ad>.json` için çizimi Rust ile okuyup
//! karşılaştırır. Fark varsa çıkış kodu 1.
//!
//! Rust'ın okuyabildiği DWG doğrudan okunur; ayrıca ürettiği kayıtlar hakemin `<ad>.dwg.dxf` dosyasıyla satır satır
//! karşılaştırılır. Henüz çevrilmemiş biçimlerde (DWG 2004+, NCZ) hakemin türettiği DXF okunur.

mod canonical;
mod compare;
mod records;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

fn main() -> ExitCode {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [refs, data] = args.as_slice() else {
        eprintln!("kullanım: pegax-diff <hakem klasörü> <testdata klasörü>");
        return ExitCode::from(2);
    };
    let mut names: Vec<String> = std::fs::read_dir(refs)
        .into_iter()
        .flatten()
        .filter_map(|e| Some(e.ok()?.file_name().to_str()?.strip_suffix(".json")?.to_owned()))
        .collect();
    names.sort();
    if names.is_empty() {
        eprintln!("{}: hakem çıktısı yok (önce referans/calistir.sh)", refs.display());
        return ExitCode::from(2);
    }
    // büyükten küçüğe, çekirdek başına bir dosya
    let size = |n: &str| std::fs::metadata(refs.join(format!("{n}.json"))).map_or(0, |m| m.len());
    names.sort_by_key(|n| std::cmp::Reverse(size(n)));
    let (next, failed) = (AtomicUsize::new(0), AtomicBool::new(false));
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, |n| n.get()) {
            s.spawn(|| {
                while let Some(n) = names.get(next.fetch_add(1, Relaxed)) {
                    if !check(refs, data, n) {
                        failed.store(true, Relaxed);
                    }
                }
            });
        }
    });
    if failed.into_inner() {
        println!("\nBAŞARISIZ: Rust çıktısı Kotlin hakeminden farklı.");
        return ExitCode::FAILURE;
    }
    println!("\nTAMAM: {} dosya hakemle aynı.", names.len());
    ExitCode::SUCCESS
}

fn check(refs: &Path, data: &Path, name: &str) -> bool {
    let derived = refs.join(name);
    let mut source = name.strip_suffix(".dxf").and_then(|n| [data, refs].map(|d| d.join(n)).into_iter().find(|p| p.exists()));
    if let Some(dwg) = &source {
        match records::compare(dwg, &derived) {
            Ok(None) => source = None,
            Ok(Some(n)) => println!("✓ {name}: {n} DXF grubu hakemle aynı"),
            Err(e) => {
                println!("✗ {name}: {e}");
                return false;
            }
        }
    }
    let t = Instant::now();
    let path = source.unwrap_or(if derived.exists() { derived } else { data.join(name) });
    let doc = match pegax_io::read_file(&path) {
        Ok(d) => d,
        Err(e) => {
            println!("✗ {name}: {e}");
            return false;
        }
    };
    let read = t.elapsed();
    let drawing = pegax_model::tessellate(&doc, Default::default());
    let total = t.elapsed();
    let mut c = match File::open(refs.join(format!("{name}.json"))) {
        Ok(f) => compare::Compare::new(f),
        Err(e) => {
            println!("✗ {name}.json: {e}");
            return false;
        }
    };
    canonical::compare(&mut c, name, &doc, &drawing);
    let ok = c.differences == 0;
    println!(
        "{} {name}: {} nesne, {} parça, {} değer karşılaştırıldı, {} fark, en büyük sapma {:.1e} (okuma {} ms, çizim {} ms)",
        if ok { "✓" } else { "✗" },
        doc.entities.len(),
        drawing.segment_count(),
        c.values,
        c.differences,
        c.max_delta,
        read.as_millis(),
        (total - read).as_millis()
    );
    for r in &c.report {
        println!("    {r}");
    }
    ok
}
