//! `pegax-diff <hakem klasörü> <testdata klasörü>`: hakemin ürettiği her `<ad>.json` için çizimi Rust ile okuyup
//! karşılaştırır. Fark varsa çıkış kodu 1.
//!
//! DWG ve NCZ doğrudan okunur; ayrıca ürettiği kayıtlar hakemin `<ad>.dxf` dosyasıyla satır satır
//! karşılaştırılır. Hakemin kaydettiği her `<ad>.r2000.dwg` için aynı çizim Rust ile de kaydedilip bayt bayt
//! karşılaştırılır.
//!
//! `pegax-diff --ncz <hakem klasörü> <dosya>…`: her çizimi `<ad>.rust.ncz` olarak yazar. Hakem bunları da okur; böylece
//! yazıcı hakemin okuyucusuyla, okuyucu da gerçek dosyalarda geçmeyen durumlarla sınanır.
#![cfg_attr(not(test), warn(clippy::unwrap_used))] // kalan `expect`lerin iletisi neden güvenli olduğunu söyler

mod canonical;
mod compare;
mod kml;
mod koordinat;
mod landxml;
mod records;
mod save;
mod yol;
mod yuzey;

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

/// Hakemin kaydettiği dosyaların son eki.
const SAVED: &str = ".r2000.dwg";

fn main() -> ExitCode {
    let args: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    if let [flag, refs, files @ ..] = args.as_slice() {
        if flag.as_os_str() == "--ncz" {
            return write_ncz(refs, files);
        }
    }
    if let [flag, file, inputs @ ..] = args.as_slice() {
        let result = match flag.to_str() {
            Some("--koordinat") => Some(koordinat::compare(file)),
            Some("--landxml") => Some(landxml::compare(file).map_err(|e| e.to_string())),
            Some("--yol") => Some(yol::compare(file)),
            Some("--kml") => Some(kml::compare(file, inputs)),
            Some("--yuzey") => Some(yuzey::compare(file, inputs)),
            _ => None,
        };
        if let Some(r) = result {
            return match r {
                Ok(true) => ExitCode::SUCCESS,
                Ok(false) => ExitCode::FAILURE,
                Err(e) => {
                    println!("✗ {e}");
                    ExitCode::FAILURE
                }
            };
        }
    }
    let [refs, data] = args.as_slice() else {
        eprintln!("kullanım: pegax-diff <hakem klasörü> <testdata klasörü>");
        return ExitCode::from(2);
    };
    let mut names: Vec<String> = std::fs::read_dir(refs)
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let n = e.ok()?.file_name().to_str()?.to_owned();
            n.strip_suffix(".json").map(str::to_owned).or_else(|| n.ends_with(SAVED).then_some(n))
        })
        .collect();
    names.sort();
    if names.is_empty() {
        eprintln!("{}: hakem çıktısı yok (önce referans/calistir.sh)", refs.display());
        return ExitCode::from(2);
    }
    // büyükten küçüğe, çekirdek başına bir dosya
    let size =
        |n: &str| std::fs::metadata(refs.join(if n.ends_with(SAVED) { n.to_owned() } else { format!("{n}.json") })).map_or(0, |m| m.len());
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

fn write_ncz(refs: &Path, files: &[PathBuf]) -> ExitCode {
    let mut ok = true;
    for f in files {
        let t = Instant::now();
        let name = f.file_name().unwrap_or_default().to_string_lossy();
        let doc = match pegax_io::read_file(f) {
            Ok(doc) => doc,
            Err(e) => {
                println!("✗ NCZ {name}: {e}");
                ok = false;
                continue;
            }
        };
        let saved = pegax_io::save(&refs.join(format!("{name}.rust.ncz")), &doc);
        match saved {
            Ok(s) => println!("NCZ {name}: {} nesne, {} kaydedilmeyen, {} ms", s.written, s.dropped, t.elapsed().as_millis()),
            // biçimin sınırı: 255 katmana sığmayan çizim NCZ olamaz
            Err(pegax_io::SaveError::TooManyLayers(n)) => println!("NCZ {name}: {n} katman, yazılmadı"),
            Err(e) => {
                println!("✗ NCZ {name}: {e:?}");
                ok = false;
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn check(refs: &Path, data: &Path, name: &str) -> bool {
    if let Some(source) = name.strip_suffix(SAVED) {
        let path = data.join(source);
        let t = Instant::now();
        // bozuk sayılı köşeyi hakemin düzenleyicisi 0 sayar, görüntüleyicisi (ve Rust belgesi) atlar; kotu eksik köşeli
        // eğride düzenleyici koordinatları kaydırır. Aynı durumlar düzgün sayılı sentetik-kayit.dxf ile karşılaştırılır, burada yalnız kaydın tamamlandığına bakılır
        if ["sentetik-1254.dxf", "sentetik-utf8.dxf"].contains(&source) {
            return match save::writes(&path) {
                Ok(()) => {
                    println!("– {name}: bozuk sayılar; kaydediliyor, hakemle karşılaştırılmadı");
                    true
                }
                Err(e) => {
                    println!("✗ {name}: {e}");
                    false
                }
            };
        }
        let saved = save::compare_dxf(&path, &refs.join(format!("{source}.r2000.dxf")));
        match &saved {
            Ok((n, len)) => println!("✓ {source}.r2000.dxf: kayıt bayt bayt aynı ({len} bayt, {n} nesne)"),
            Err(e) => println!("✗ {source}.r2000.dxf: kayıt farklı: {e}"),
        }
        return match save::compare(&path, &refs.join(name)) {
            Ok((s, len)) => {
                println!(
                    "✓ {name}: kayıt bayt bayt aynı ({len} bayt, {} nesne, {} kaydedilmeyen, {} ms)",
                    s.written,
                    s.dropped,
                    t.elapsed().as_millis()
                );
                saved.is_ok()
            }
            Err(e) => {
                println!("✗ {name}: kayıt farklı: {e}");
                false
            }
        };
    }
    let derived = refs.join(name);
    let source = name.strip_suffix(".dxf").and_then(|n| [data, refs].map(|d| d.join(n)).into_iter().find(|p| p.exists()));
    if let Some(dwg) = &source {
        match records::compare(dwg, &derived) {
            Ok(n) => println!("✓ {name}: {n} DXF grubu hakemle aynı"),
            Err(e) => {
                println!("✗ {name}: {e}");
                return false;
            }
        }
    }
    let t = Instant::now();
    // Hakem NCZ'yi DXF metninden çözer, sayı çözücüsü 17 basamaklı sayının son bitini yitirir; bu, eşikteki bir köşede
    // üçgenlemeyi değiştirebilir. Kayıtlar yukarıda bit bit karşılaştırıldı; çizim aynı metinden karşılaştırılır.
    let source = source.filter(|p| !(derived.exists() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ncz"))));
    let path = source.unwrap_or(if derived.exists() { derived } else { data.join(name) });
    let doc = match save::read(&path) {
        Ok(mut d) => {
            d.reduce();
            d
        }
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
