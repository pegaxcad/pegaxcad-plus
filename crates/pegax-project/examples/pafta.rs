//! Komut satırından pafta: `pafta <çizim> <çıktı.pdf> <iş.json> [arazi ayarları.json]` (iş: `pegax_project::Job`).

use pegax_project::Work;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<_> = std::env::args_os().skip(1).collect();
    let [drawing, out, job, ..] = &a[..] else { return Err("kullanım: pafta <çizim> <çıktı.pdf> <iş.json> [arazi.json]".into()) };
    let read = |p: &std::ffi::OsString| -> std::io::Result<Vec<u8>> { std::fs::read(p) };
    let w = Work::open(drawing.into())?.0;
    if let Some(t) = a.get(3) {
        w.current_terrain().update(&serde_json::from_slice(&read(t)?)?);
    }
    let t = std::time::Instant::now();
    let r = w.plot_to(&serde_json::from_slice(&read(job)?)?, out.as_ref()).map_err(|e| format!("{e:?}"))?;
    println!("{} sayfa, ölçek 1:{:?}, sığmayan {}, {:.2?}", r.pages, r.fit, r.large, t.elapsed());
    Ok(())
}
